//! Importación y exportación de archivos iCalendar (RFC 5545).
//!
//! Se soportan VEVENT y VTODO, fechas con o sin hora, RRULE, EXDATE,
//! RECURRENCE-ID como excepción y deduplicación por UID.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use icalendar::{
    Calendar as IcsCalendar, CalendarComponent, CalendarDateTime, Component, DatePerhapsTime,
    Event as IcsEvent, EventLike, EventStatus, Property, Todo as IcsTodo, TodoStatus,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{EventInput, TaskInput};
use crate::service::{self, ServiceError};

const MAX_ICS_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub events_created: i32,
    pub events_updated: i32,
    pub tasks_created: i32,
    pub tasks_updated: i32,
    pub skipped: i32,
    pub errors: Vec<String>,
}

impl ImportReport {
    fn error(&mut self, message: String) {
        self.skipped += 1;
        if self.errors.len() < 25 {
            self.errors.push(message);
        }
    }
}

struct Moment {
    all_day: bool,
    local: NaiveDateTime,
    utc: DateTime<Utc>,
    timezone: Tz,
}

#[derive(Clone)]
struct ParsedEvent {
    uid: String,
    recurrence_id: Option<DatePerhapsTime>,
    input: EventInput,
    exdates: Vec<String>,
}

struct ParsedTask {
    uid: String,
    input: TaskInput,
    completed_at: Option<String>,
}

fn format_local(value: NaiveDateTime) -> String {
    value.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn format_utc(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn now_string() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn to_utc(timezone: Tz, local: NaiveDateTime) -> Result<DateTime<Utc>, ServiceError> {
    use chrono::LocalResult;
    match timezone.from_local_datetime(&local) {
        LocalResult::Single(value) => Ok(value.with_timezone(&Utc)),
        LocalResult::Ambiguous(first, _) => Ok(first.with_timezone(&Utc)),
        LocalResult::None => Err(ServiceError::InvalidIcs(
            "una fecha cae en un hueco de cambio de hora".into(),
        )),
    }
}

fn moment_from(value: &DatePerhapsTime, fallback: Tz) -> Result<Moment, ServiceError> {
    match value {
        DatePerhapsTime::Date(date) => {
            let local = date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| ServiceError::InvalidIcs("fecha de todo el día inválida".into()))?;
            Ok(Moment {
                all_day: true,
                local,
                utc: Utc.from_utc_datetime(&local),
                timezone: fallback,
            })
        }
        DatePerhapsTime::DateTime(CalendarDateTime::Utc(value)) => Ok(Moment {
            all_day: false,
            // Un DTSTART en UTC no tiene zona propia: se muestra y edita en
            // la zona de la aplicación, conservando el instante.
            local: value.with_timezone(&fallback).naive_local(),
            utc: *value,
            timezone: fallback,
        }),
        DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone { date_time, tzid }) => {
            let timezone: Tz = tzid.parse().map_err(|_| {
                ServiceError::InvalidIcs(format!("la zona horaria «{tzid}» no es válida"))
            })?;
            Ok(Moment {
                all_day: false,
                local: *date_time,
                utc: to_utc(timezone, *date_time)?,
                timezone,
            })
        }
        DatePerhapsTime::DateTime(CalendarDateTime::Floating(value)) => Ok(Moment {
            all_day: false,
            local: *value,
            utc: to_utc(fallback, *value)?,
            timezone: fallback,
        }),
    }
}

fn parse_ical_value(
    value: &str,
    tzid: Option<&str>,
    value_is_date: bool,
    fallback: Tz,
) -> Result<Moment, ServiceError> {
    let value = value.trim();
    if value_is_date || value.len() == 8 {
        let date = NaiveDate::parse_from_str(value, "%Y%m%d")
            .map_err(|_| ServiceError::InvalidIcs(format!("fecha inválida: {value}")))?;
        return moment_from(&DatePerhapsTime::Date(date), fallback);
    }
    if let Some(utc) = value.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S")
            .or_else(|_| NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M"))
            .map_err(|_| ServiceError::InvalidIcs(format!("fecha UTC inválida: {value}")))?;
        return Ok(Moment {
            all_day: false,
            local: naive,
            utc: Utc.from_utc_datetime(&naive),
            timezone: Tz::UTC,
        });
    }
    let naive = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M"))
        .map_err(|_| ServiceError::InvalidIcs(format!("fecha y hora inválidas: {value}")))?;
    let timezone: Tz = match tzid {
        Some(tzid) => tzid.parse().map_err(|_| {
            ServiceError::InvalidIcs(format!("la zona horaria «{tzid}» no es válida"))
        })?,
        None => fallback,
    };
    Ok(Moment {
        all_day: false,
        local: naive,
        utc: to_utc(timezone, naive)?,
        timezone,
    })
}

fn truncate_chars(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

fn importable_url(value: &str) -> String {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    if value.chars().count() <= 2048
        && !value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        && (value.is_empty() || lower.starts_with("http://") || lower.starts_with("https://"))
    {
        value.to_string()
    } else {
        String::new()
    }
}

fn parse_duration(value: &str) -> Option<chrono::Duration> {
    let value = value.trim();
    let mut chars = value.chars();
    if chars.next()? != 'P' {
        return None;
    }
    let mut total = chrono::Duration::zero();
    let mut number = String::new();
    for character in chars {
        if character == 'T' {
            continue;
        }
        if character.is_ascii_digit() {
            number.push(character);
            continue;
        }
        let amount: i64 = number.parse().ok()?;
        number.clear();
        total += match character.to_ascii_uppercase() {
            'W' => chrono::Duration::weeks(amount),
            'D' => chrono::Duration::days(amount),
            'H' => chrono::Duration::hours(amount),
            'M' => chrono::Duration::minutes(amount),
            'S' => chrono::Duration::seconds(amount),
            _ => return None,
        };
    }
    number.is_empty().then_some(total)
}

fn event_status(value: Option<EventStatus>) -> &'static str {
    match value {
        Some(EventStatus::Tentative) => "tentative",
        Some(EventStatus::Cancelled) => "cancelled",
        _ => "confirmed",
    }
}

fn task_status(value: Option<TodoStatus>) -> &'static str {
    match value {
        Some(TodoStatus::Completed) => "completed",
        Some(TodoStatus::Cancelled) => "cancelled",
        _ => "pending",
    }
}

fn task_priority(value: Option<u32>) -> i32 {
    match value.unwrap_or(0) {
        1..=4 => 3,
        5 => 2,
        6..=9 => 1,
        _ => 0,
    }
}

fn ics_priority(value: i32) -> u32 {
    match value {
        3 => 1,
        2 => 5,
        1 => 9,
        _ => 0,
    }
}

fn parse_event(event: &IcsEvent, fallback: Tz) -> Result<ParsedEvent, ServiceError> {
    let start = event
        .get_start()
        .ok_or_else(|| ServiceError::InvalidIcs("VEVENT sin DTSTART".into()))?;
    let start = moment_from(&start, fallback)?;
    let timezone = start.timezone;

    let end = match event.get_end() {
        Some(value) => moment_from(&value, timezone)?,
        None => {
            let duration = match event.property_value("DURATION") {
                Some(value) => parse_duration(value)
                    .ok_or_else(|| ServiceError::InvalidIcs("DURATION inválido".into()))?,
                None => {
                    if start.all_day {
                        chrono::Duration::days(1)
                    } else {
                        chrono::Duration::hours(1)
                    }
                }
            };
            if start.all_day {
                let days = duration.num_days().max(1);
                let end = start.local.date() + chrono::Duration::days(days);
                moment_from(&DatePerhapsTime::Date(end), timezone)?
            } else {
                moment_from(
                    &DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone {
                        date_time: start.local + duration,
                        tzid: timezone.name().to_string(),
                    }),
                    timezone,
                )?
            }
        }
    };

    let uid = event
        .get_uid()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("import-{}", Uuid::now_v7()));

    let start_input = if start.all_day {
        start.local.date().format("%Y-%m-%d").to_string()
    } else {
        start.local.format("%Y-%m-%dT%H:%M").to_string()
    };
    let end_input = if start.all_day {
        let end_date = if end.all_day {
            end.local.date()
        } else {
            end.utc.with_timezone(&timezone).date_naive()
        };
        end_date.format("%Y-%m-%d").to_string()
    } else {
        end.utc
            .with_timezone(&timezone)
            .naive_local()
            .format("%Y-%m-%dT%H:%M")
            .to_string()
    };

    let mut exdates = Vec::new();
    if let Some(properties) = event.multi_properties().get("EXDATE") {
        for property in properties {
            let value_is_date = property
                .params()
                .get("VALUE")
                .map(|param| param.value().eq_ignore_ascii_case("DATE"))
                .unwrap_or(false);
            let tzid = property.params().get("TZID").map(|param| param.value());
            for value in property.value().split(',') {
                let moment = parse_ical_value(value, tzid, value_is_date, timezone)?;
                let key = if start.all_day {
                    moment.local.date().format("%Y-%m-%d").to_string()
                } else {
                    format_local(moment.utc.with_timezone(&timezone).naive_local())
                };
                exdates.push(key);
            }
        }
    }

    let recurrence_id = event.get_recurrence_id();

    let rrule = event.property_value("RRULE").map(|value| {
        value
            .trim()
            .trim_start_matches("RRULE:")
            .to_ascii_uppercase()
    });

    Ok(ParsedEvent {
        uid: uid.clone(),
        recurrence_id,
        exdates,
        input: EventInput {
            calendar_id: String::new(),
            title: truncate_chars(
                event
                    .get_summary()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or("Evento importado"),
                200,
            ),
            description: truncate_chars(event.get_description().unwrap_or(""), 4000),
            location: truncate_chars(event.get_location().unwrap_or(""), 500),
            url: importable_url(event.get_url().unwrap_or("")),
            start: start_input,
            end: end_input,
            all_day: start.all_day,
            timezone: timezone.name().to_string(),
            status: event_status(event.get_status()).to_string(),
            rrule,
            uid: Some(uid),
        },
    })
}

fn parse_task(todo: &IcsTodo, fallback: Tz) -> Result<ParsedTask, ServiceError> {
    let uid = todo
        .get_uid()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("import-{}", Uuid::now_v7()));

    if todo.property_value("DUE").is_some() && todo.get_due().is_none() {
        return Err(ServiceError::InvalidIcs("DUE inválido en VTODO".into()));
    }
    let due = todo
        .get_due()
        .map(|value| moment_from(&value, fallback))
        .transpose()?
        .or_else(|| {
            todo.get_start()
                .and_then(|value| moment_from(&value, fallback).ok())
        });
    let due_local = due.map(|moment| moment.local.date().format("%Y-%m-%d").to_string());
    let completed_at = todo.get_completed().map(format_utc);

    Ok(ParsedTask {
        uid: uid.clone(),
        completed_at,
        input: TaskInput {
            calendar_id: String::new(),
            title: truncate_chars(
                todo.get_summary()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or("Tarea importada"),
                200,
            ),
            description: truncate_chars(todo.get_description().unwrap_or(""), 4000),
            status: task_status(todo.get_status()).to_string(),
            priority: task_priority(todo.get_priority()),
            due_local,
            uid: Some(uid),
        },
    })
}

fn find_by_uid(
    conn: &Connection,
    table: &str,
    user_id: &str,
    uid: &str,
) -> Result<Option<String>, ServiceError> {
    debug_assert!(matches!(table, "events" | "tasks"));
    conn.query_row(
        &format!(
            "SELECT id FROM {table}
             WHERE user_id = ?1 AND deleted_at IS NULL
               AND (uid = ?2 OR (uid IS NULL AND id = ?2))"
        ),
        params![user_id, uid],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn replace_exdates(
    conn: &Connection,
    user_id: &str,
    event_id: &str,
    exdates: &[String],
) -> Result<(), ServiceError> {
    conn.execute("DELETE FROM event_exdates WHERE event_id = ?1", [event_id])?;
    for key in exdates {
        conn.execute(
            "INSERT OR IGNORE INTO event_exdates (event_id, user_id, occurrence_local, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![event_id, user_id, key, now_string()],
        )?;
    }
    Ok(())
}

fn occurrence_key(
    value: &DatePerhapsTime,
    master_timezone: Tz,
    master_all_day: bool,
) -> Result<String, ServiceError> {
    let moment = moment_from(value, master_timezone)?;
    if master_all_day {
        Ok(moment.local.date().format("%Y-%m-%d").to_string())
    } else {
        Ok(format_local(
            moment.utc.with_timezone(&master_timezone).naive_local(),
        ))
    }
}

pub fn import_ics(
    conn: &mut Connection,
    content: &str,
    calendar_id: &str,
    timezone: &str,
) -> Result<ImportReport, ServiceError> {
    if content.len() > MAX_ICS_BYTES {
        return Err(ServiceError::IcsTooLarge);
    }
    let user_id = service::local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let calendar_exists: i64 = conn.query_row(
        "SELECT count(*) FROM calendars
         WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![calendar_id, user_id],
        |row| row.get(0),
    )?;
    if calendar_exists == 0 {
        return Err(ServiceError::CalendarNotFound);
    }
    let fallback: Tz = timezone
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(timezone.to_string()))?;
    let calendar: IcsCalendar = content
        .parse()
        .map_err(|error| ServiceError::InvalidIcs(format!("{error:?}")))?;

    let mut report = ImportReport::default();
    let mut events = Vec::new();
    let mut tasks = Vec::new();
    for (index, component) in calendar.components.into_iter().enumerate() {
        match component {
            CalendarComponent::Event(event) => match parse_event(&event, fallback) {
                Ok(event) => events.push(event),
                Err(error) => report.error(format!("elemento {}: {error}", index + 1)),
            },
            CalendarComponent::Todo(todo) => match parse_task(&todo, fallback) {
                Ok(task) => tasks.push(task),
                Err(error) => report.error(format!("elemento {}: {error}", index + 1)),
            },
            _ => {}
        }
    }

    let mut event_ids: HashMap<String, String> = HashMap::new();
    let mut event_zones: HashMap<String, (Tz, bool)> = HashMap::new();
    for mut parsed in events
        .iter()
        .filter(|event| event.recurrence_id.is_none())
        .cloned()
    {
        parsed.input.calendar_id = calendar_id.to_string();
        let existing = find_by_uid(conn, "events", &user_id, &parsed.uid)?;
        let event_id = match existing {
            Some(id) => {
                if let Err(error) = service::update_event(conn, &id, &parsed.input) {
                    report.error(format!("evento «{}»: {error}", parsed.input.title));
                    continue;
                }
                report.events_updated += 1;
                id
            }
            None => match service::create_event(conn, &parsed.input) {
                Ok(event) => {
                    report.events_created += 1;
                    event.id
                }
                Err(error) => {
                    report.error(format!("evento «{}»: {error}", parsed.input.title));
                    continue;
                }
            },
        };
        replace_exdates(conn, &user_id, &event_id, &parsed.exdates)?;
        let timezone = parsed
            .input
            .timezone
            .parse::<Tz>()
            .map_err(|_| ServiceError::InvalidTimezone(parsed.input.timezone.clone()))?;
        event_zones.insert(parsed.uid.clone(), (timezone, parsed.input.all_day));
        event_ids.insert(parsed.uid.clone(), event_id);
    }

    for mut parsed in events
        .into_iter()
        .filter(|event| event.recurrence_id.is_some())
    {
        let Some(event_id) = event_ids.get(&parsed.uid).cloned().or_else(|| {
            find_by_uid(conn, "events", &user_id, &parsed.uid)
                .ok()
                .flatten()
        }) else {
            report.error(format!(
                "excepción «{}» sin evento maestro para el UID {}",
                parsed.input.title, parsed.uid
            ));
            continue;
        };
        let Some(recurrence_id) = parsed.recurrence_id.take() else {
            continue;
        };
        let (master_timezone, master_all_day) = match event_zones.get(&parsed.uid) {
            Some(value) => *value,
            None => {
                let (timezone, all_day): (String, i64) = conn.query_row(
                    "SELECT timezone, all_day FROM events WHERE id = ?1",
                    [&event_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                let timezone = timezone
                    .parse::<Tz>()
                    .map_err(|_| ServiceError::InvalidTimezone(timezone))?;
                (timezone, all_day != 0)
            }
        };
        let occurrence = match occurrence_key(&recurrence_id, master_timezone, master_all_day) {
            Ok(value) => value,
            Err(error) => {
                report.error(format!("excepción «{}»: {error}", parsed.input.title));
                continue;
            }
        };
        parsed.input.calendar_id = calendar_id.to_string();
        parsed.input.rrule = None;
        if let Err(error) =
            service::update_event_occurrence(conn, &event_id, &occurrence, &parsed.input)
        {
            report.error(format!("excepción «{}»: {error}", parsed.input.title));
        } else {
            report.events_updated += 1;
        }
    }

    for mut parsed in tasks {
        parsed.input.calendar_id = calendar_id.to_string();
        let existing = find_by_uid(conn, "tasks", &user_id, &parsed.uid)?;
        let task_id = match existing {
            Some(id) => {
                if let Err(error) = service::update_task(conn, &id, &parsed.input) {
                    report.error(format!("tarea «{}»: {error}", parsed.input.title));
                    continue;
                }
                report.tasks_updated += 1;
                id
            }
            None => match service::create_task(conn, &parsed.input) {
                Ok(task) => {
                    report.tasks_created += 1;
                    task.id
                }
                Err(error) => {
                    report.error(format!("tarea «{}»: {error}", parsed.input.title));
                    continue;
                }
            },
        };
        if let Some(completed_at) = parsed.completed_at {
            conn.execute(
                "UPDATE tasks SET completed_at = ?2 WHERE id = ?1",
                params![task_id, completed_at],
            )?;
        }
    }

    Ok(report)
}

fn date_property(value: &str, key: &str, timezone: Option<&str>) -> Property {
    let mut property = Property::new(key, value);
    if let Some(timezone) = timezone {
        property.add_parameter("TZID", timezone);
    } else {
        property.add_parameter("VALUE", "DATE");
    }
    property.done()
}

fn ics_date_time(local: &str, timezone: &str) -> DatePerhapsTime {
    let naive = NaiveDateTime::parse_from_str(local, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(local, "%Y-%m-%dT%H:%M"))
        .unwrap_or_else(|_| {
            NaiveDate::from_ymd_opt(1970, 1, 1)
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .unwrap()
        });
    DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone {
        date_time: naive,
        tzid: timezone.to_string(),
    })
}

fn ics_event_from_row(row: &rusqlite::Row<'_>, uid: Option<&str>) -> rusqlite::Result<IcsEvent> {
    let id: String = row.get(0)?;
    let title: String = row.get(2)?;
    let description: String = row.get(3)?;
    let location: String = row.get(4)?;
    let url: String = row.get(5)?;
    let start_local: String = row.get(8)?;
    let end_local: String = row.get(9)?;
    let all_day: i64 = row.get(10)?;
    let timezone: String = row.get(11)?;
    let status: String = row.get(12)?;

    let mut event = IcsEvent::new();
    event.uid(uid.unwrap_or(&id)).summary(&title);
    if !description.is_empty() {
        event.description(&description);
    }
    if !location.is_empty() {
        event.location(&location);
    }
    if !url.is_empty() {
        event.url(&url);
    }
    if all_day != 0 {
        if let Ok(date) = NaiveDate::parse_from_str(&start_local, "%Y-%m-%d") {
            event.starts(date);
        }
        if let Ok(date) = NaiveDate::parse_from_str(&end_local, "%Y-%m-%d") {
            event.ends(date);
        }
    } else {
        event.starts(ics_date_time(&start_local, &timezone));
        event.ends(ics_date_time(&end_local, &timezone));
    }
    event.status(match status.as_str() {
        "tentative" => EventStatus::Tentative,
        "cancelled" => EventStatus::Cancelled,
        _ => EventStatus::Confirmed,
    });
    Ok(event.done())
}

#[allow(clippy::too_many_arguments)]
fn push_event(
    calendar: &mut IcsCalendar,
    event: IcsEvent,
    exdates: &[String],
    all_day: bool,
    timezone: &str,
    occurrence: Option<&str>,
    occurrence_all_day: bool,
    occurrence_timezone: &str,
) {
    let mut event = event;
    for exdate in exdates {
        if all_day {
            if let Ok(date) = NaiveDate::parse_from_str(exdate, "%Y-%m-%d") {
                event.exdate(date);
            }
        } else {
            event.exdate(ics_date_time(exdate, timezone));
        }
    }
    if let Some(occurrence) = occurrence {
        let property = if occurrence_all_day {
            let value = NaiveDate::parse_from_str(occurrence, "%Y-%m-%d")
                .map(|value| value.format("%Y%m%d").to_string())
                .unwrap_or_else(|_| occurrence.replace('-', ""));
            date_property(&value, "RECURRENCE-ID", None)
        } else {
            let value = NaiveDateTime::parse_from_str(occurrence, "%Y-%m-%dT%H:%M:%S")
                .map(|value| value.format("%Y%m%dT%H%M%S").to_string())
                .unwrap_or_else(|_| occurrence.replace(['-', ':'], ""));
            date_property(&value, "RECURRENCE-ID", Some(occurrence_timezone))
        };
        event.append_property(property);
    }
    calendar.push(event);
}

pub fn export_ics(
    conn: &Connection,
    calendar_id: &str,
    timezone: &str,
) -> Result<String, ServiceError> {
    timezone
        .parse::<Tz>()
        .map_err(|_| ServiceError::InvalidTimezone(timezone.to_string()))?;
    let user_id = service::local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let calendar_name: String = conn
        .query_row(
            "SELECT name FROM calendars
             WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
            params![calendar_id, user_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(ServiceError::CalendarNotFound)?;

    let mut calendar = IcsCalendar::new();
    calendar.name(&calendar_name).timezone(timezone);

    let mut statement = conn.prepare(
        "SELECT id, uid, title, description, location, url, start_utc, end_utc,
                start_local, end_local, all_day, timezone, status, rrule
         FROM events
         WHERE calendar_id = ?1 AND user_id = ?2 AND deleted_at IS NULL
         ORDER BY start_utc, title",
    )?;
    let mut rows = statement.query(params![calendar_id, user_id])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let uid: Option<String> = row.get(1)?;
        let all_day: i64 = row.get(10)?;
        let timezone: String = row.get(11)?;
        let rrule: Option<String> = row.get(13)?;
        let mut event = ics_event_from_row(row, uid.as_deref())?;
        if let Some(rule) = rrule {
            event.append_property(Property::new("RRULE", rule));
        }
        let exdates = load_export_exdates(conn, &id)?;
        push_event(
            &mut calendar,
            event,
            &exdates,
            all_day != 0,
            &timezone,
            None,
            false,
            &timezone,
        );
    }

    let mut override_statement = conn.prepare(
        "SELECT o.title, o.description, o.location, o.url, o.start_utc, o.end_utc,
                o.start_local, o.end_local, o.all_day, o.timezone, o.status,
                o.occurrence_local, e.uid, e.id, e.timezone, e.all_day
         FROM event_overrides o
         JOIN events e ON e.id = o.event_id
         WHERE e.calendar_id = ?1 AND o.user_id = ?2 AND o.deleted_at IS NULL
           AND e.deleted_at IS NULL
         ORDER BY o.start_utc",
    )?;
    let mut overrides = override_statement.query(params![calendar_id, user_id])?;
    while let Some(row) = overrides.next()? {
        let title: String = row.get(0)?;
        let description: String = row.get(1)?;
        let location: String = row.get(2)?;
        let url: String = row.get(3)?;
        let start_local: String = row.get(6)?;
        let end_local: String = row.get(7)?;
        let all_day: i64 = row.get(8)?;
        let timezone: String = row.get(9)?;
        let status: String = row.get(10)?;
        let occurrence: String = row.get(11)?;
        let uid: Option<String> = row.get(12)?;
        let id: String = row.get(13)?;
        let master_timezone: String = row.get(14)?;
        let master_all_day: i64 = row.get(15)?;
        let mut event = IcsEvent::new();
        event.uid(uid.as_deref().unwrap_or(&id)).summary(&title);
        if !description.is_empty() {
            event.description(&description);
        }
        if !location.is_empty() {
            event.location(&location);
        }
        if !url.is_empty() {
            event.url(&url);
        }
        if all_day != 0 {
            if let Ok(date) = NaiveDate::parse_from_str(&start_local, "%Y-%m-%d") {
                event.starts(date);
            }
            if let Ok(date) = NaiveDate::parse_from_str(&end_local, "%Y-%m-%d") {
                event.ends(date);
            }
        } else {
            event.starts(ics_date_time(&start_local, &timezone));
            event.ends(ics_date_time(&end_local, &timezone));
        }
        event.status(match status.as_str() {
            "tentative" => EventStatus::Tentative,
            "cancelled" => EventStatus::Cancelled,
            _ => EventStatus::Confirmed,
        });
        push_event(
            &mut calendar,
            event.done(),
            &[],
            all_day != 0,
            &timezone,
            Some(&occurrence),
            master_all_day != 0,
            &master_timezone,
        );
    }

    let mut task_statement = conn.prepare(
        "SELECT id, uid, title, description, status, priority, due_local, completed_at
         FROM tasks
         WHERE calendar_id = ?1 AND user_id = ?2 AND deleted_at IS NULL
         ORDER BY due_local, title",
    )?;
    let mut tasks = task_statement.query(params![calendar_id, user_id])?;
    while let Some(row) = tasks.next()? {
        let id: String = row.get(0)?;
        let uid: Option<String> = row.get(1)?;
        let title: String = row.get(2)?;
        let description: String = row.get(3)?;
        let status: String = row.get(4)?;
        let priority: i64 = row.get(5)?;
        let due: Option<String> = row.get(6)?;
        let completed_at: Option<String> = row.get(7)?;
        let mut todo = IcsTodo::new();
        todo.uid(uid.as_deref().unwrap_or(&id))
            .summary(&title)
            .priority(ics_priority(priority as i32));
        if !description.is_empty() {
            todo.description(&description);
        }
        if let Some(due) = due.and_then(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d").ok())
        {
            todo.due(due);
        }
        todo.status(match status.as_str() {
            "completed" => TodoStatus::Completed,
            "cancelled" => TodoStatus::Cancelled,
            _ => TodoStatus::NeedsAction,
        });
        if let Some(completed_at) =
            completed_at.and_then(|value| DateTime::parse_from_rfc3339(&value).ok())
        {
            todo.completed(completed_at.with_timezone(&Utc));
        }
        calendar.push(todo.done());
    }

    Ok(calendar.to_string())
}

fn load_export_exdates(conn: &Connection, event_id: &str) -> Result<Vec<String>, ServiceError> {
    let mut statement = conn.prepare(
        "SELECT occurrence_local FROM event_exdates WHERE event_id = ?1 ORDER BY occurrence_local",
    )?;
    let rows = statement.query_map([event_id], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EventInput, TaskInput};

    fn onboarded() -> Connection {
        let mut conn = Connection::open_in_memory().expect("memoria");
        conn.pragma_update(None, "foreign_keys", "ON").expect("fk");
        crate::db::migrate(&mut conn).expect("migrar");
        service::complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
        conn
    }

    fn calendar_id(conn: &Connection) -> String {
        service::bootstrap(conn).expect("bootstrap").calendars[0]
            .id
            .clone()
    }

    fn event_input(calendar_id: &str) -> EventInput {
        EventInput {
            calendar_id: calendar_id.into(),
            title: "Reunión exportada".into(),
            description: "Sala 1".into(),
            location: "Oficina".into(),
            url: "https://example.com".into(),
            start: "2026-12-14T10:00".into(),
            end: "2026-12-14T11:00".into(),
            all_day: false,
            timezone: "America/Mexico_City".into(),
            status: "confirmed".into(),
            rrule: Some("FREQ=WEEKLY;COUNT=3".into()),
            uid: None,
        }
    }

    fn task_input(calendar_id: &str) -> TaskInput {
        TaskInput {
            calendar_id: calendar_id.into(),
            title: "Pagar renta".into(),
            description: "Casa".into(),
            status: "pending".into(),
            priority: 3,
            due_local: Some("2026-12-20".into()),
            uid: None,
        }
    }

    #[test]
    fn importa_ics_de_google_con_rrule_exdate_y_tarea() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Google Inc//Google Calendar//EN\r\nBEGIN:VEVENT\r\nUID:google-1\r\nDTSTART;TZID=America/Mexico_City:20261214T100000\r\nDTEND;TZID=America/Mexico_City:20261214T110000\r\nSUMMARY:Reunión importada\r\nDESCRIPTION:Línea 1\\nLínea 2\r\nLOCATION:Oficina\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nEXDATE;TZID=America/Mexico_City:20261221T100000\r\nSTATUS:CONFIRMED\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:google-task-1\r\nSUMMARY:Pagar renta\r\nDUE;VALUE=DATE:20261220\r\nPRIORITY:1\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 1);
        assert_eq!(report.tasks_created, 1);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        assert_eq!(events.len(), 2, "EXDATE elimina el 21");
        assert!(
            events
                .iter()
                .all(|event| event.title == "Reunión importada")
        );
        assert!(events[0].description.contains("Línea 2"));

        let tasks = service::list_tasks(&conn).expect("tareas");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].due_local.as_deref(), Some("2026-12-20"));
        assert_eq!(tasks[0].priority, 3);

        let again =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("reimportar");
        assert_eq!(again.events_created, 0);
        assert_eq!(again.events_updated, 1);
        assert_eq!(again.tasks_created, 0);
        assert_eq!(again.tasks_updated, 1);
        assert_eq!(
            service::list_events(
                &conn,
                "2026-12-01T00:00:00Z",
                "2027-01-01T00:00:00Z",
                "America/Mexico_City"
            )
            .expect("eventos")
            .len(),
            2
        );
    }

    #[test]
    fn importa_todo_el_dia_y_excepcion_de_serie() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:serie-1\r\nRECURRENCE-ID;TZID=America/Mexico_City:20261215T090000\r\nDTSTART;TZID=America/Mexico_City:20261215T120000\r\nDTEND;TZID=America/Mexico_City:20261215T130000\r\nSUMMARY:Movida\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:serie-1\r\nDTSTART;TZID=America/Mexico_City:20261214T090000\r\nDTEND;TZID=America/Mexico_City:20261214T100000\r\nSUMMARY:Serie original\r\nRRULE:FREQ=DAILY;COUNT=3\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:apple-1\r\nDTSTART;VALUE=DATE:20261216\r\nDTEND;VALUE=DATE:20261217\r\nSUMMARY:Todo el día\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 2);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        let moved = events
            .iter()
            .find(|event| event.title == "Movida")
            .expect("excepción");
        assert_eq!(moved.start_local, "2026-12-15T12:00:00");
        assert_eq!(moved.occurrence_id, "2026-12-15T09:00:00");
        assert!(
            events
                .iter()
                .any(|event| event.all_day && event.title == "Todo el día")
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| event.title == "Serie original")
                .count(),
            2,
            "el 15 se reemplaza por la excepción"
        );
    }

    #[test]
    fn exporta_e_importa_round_trip() {
        let mut source = onboarded();
        let source_calendar = calendar_id(&source);
        service::create_event(&mut source, &event_input(&source_calendar)).expect("evento");
        service::create_task(&mut source, &task_input(&source_calendar)).expect("tarea");
        let exported =
            export_ics(&source, &source_calendar, "America/Mexico_City").expect("exportar");
        assert!(exported.contains("BEGIN:VEVENT"));
        assert!(exported.contains("RRULE:FREQ=WEEKLY;COUNT=3"));
        assert!(exported.contains("BEGIN:VTODO"));

        let mut target = onboarded();
        let target_calendar = calendar_id(&target);
        let report = import_ics(
            &mut target,
            &exported,
            &target_calendar,
            "America/Mexico_City",
        )
        .expect("importar");
        assert_eq!(report.events_created, 1);
        assert_eq!(report.tasks_created, 1);
        let events = service::list_events(
            &target,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        assert_eq!(events.len(), 3);
        assert!(
            events
                .iter()
                .all(|event| event.url == "https://example.com")
        );
        let tasks = service::list_tasks(&target).expect("tareas");
        assert_eq!(tasks[0].title, "Pagar renta");
        assert_eq!(tasks[0].priority, 3);
    }

    #[test]
    fn exporta_exdate_y_recurrence_id() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let event = service::create_event(&mut conn, &event_input(&calendar)).expect("evento");
        service::delete_event_occurrence(&mut conn, &event.id, "2026-12-21T10:00:00")
            .expect("exdate");

        let work = service::create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");
        let mut moved = event_input(&calendar);
        moved.calendar_id = work.id.clone();
        moved.start = "2026-12-28T12:00".into();
        moved.end = "2026-12-28T13:00".into();
        moved.title = "Movida".into();
        service::update_event_occurrence(&mut conn, &event.id, "2026-12-28T10:00:00", &moved)
            .expect("override");

        let exported = export_ics(&conn, &calendar, "America/Mexico_City").expect("exportar");
        assert!(exported.contains("EXDATE;TZID=America/Mexico_City:20261221T100000"));
        assert!(exported.contains("RECURRENCE-ID;TZID=America/Mexico_City:20261228T100000"));
        assert!(exported.contains("SUMMARY:Movida"));
    }

    #[test]
    fn importa_variantes_de_fechas_estados_y_prioridades() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:utc\r\nDTSTART:20261215T160000Z\r\nDTEND:20261215T170000Z\r\nSUMMARY:UTC\r\nSTATUS:TENTATIVE\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:flotante\r\nDTSTART:20261216T090000\r\nDTEND:20261216T100000\r\nSUMMARY:Flotante\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:sin-fin\r\nDTSTART:20261217T090000\r\nSUMMARY:Sin fin\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:sin-titulo\r\nDTSTART;VALUE=DATE:20261218\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:tarea-alta\r\nSUMMARY:Tarea alta\r\nPRIORITY:1\r\nSTATUS:IN-PROCESS\r\nDUE:20261219T090000Z\r\nEND:VTODO\r\nBEGIN:VTODO\r\nUID:tarea-cancelada\r\nSUMMARY:Tarea cancelada\r\nPRIORITY:0\r\nSTATUS:CANCELLED\r\nCOMPLETED:20261212T120000Z\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 4);
        assert_eq!(report.tasks_created, 2);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        assert_eq!(events.len(), 4);
        assert!(events.iter().any(|event| event.status == "tentative"));
        assert!(events.iter().any(|event| event.status == "cancelled"));
        let default_end = events
            .iter()
            .find(|event| event.title == "Sin fin")
            .expect("sin fin");
        assert_eq!(default_end.end_local, "2026-12-17T10:00:00");
        assert!(events.iter().any(|event| event.title == "Evento importado"));
        assert!(
            events
                .iter()
                .any(|event| event.start_local == "2026-12-15T10:00:00")
        );

        let tasks = service::list_tasks(&conn).expect("tareas");
        assert_eq!(tasks.len(), 2);
        assert!(
            tasks
                .iter()
                .any(|task| task.priority == 3 && task.status == "pending")
        );
        assert!(
            tasks
                .iter()
                .any(|task| task.status == "cancelled" && task.completed_at.is_some())
        );
    }

    #[test]
    fn reporta_elementos_invalidos_sin_abortar_el_archivo() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:zona-mala\r\nDTSTART;TZID=Marte/Olympus:20261214T100000\r\nSUMMARY:Zona mala\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:sin-inicio\r\nSUMMARY:Sin inicio\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:tarea-mala\r\nSUMMARY:Tarea mala\r\nDUE;VALUE=DATE:20261340\r\nEND:VTODO\r\nBEGIN:VEVENT\r\nUID:valido\r\nDTSTART:20261214T100000Z\r\nDTEND:20261214T110000Z\r\nSUMMARY:Válido\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 1);
        assert_eq!(report.skipped, 3);
        assert_eq!(report.errors.len(), 3);
        assert!(
            report
                .errors
                .iter()
                .any(|error| error.contains("Marte/Olympus"))
        );
        assert!(report.errors.iter().any(|error| error.contains("DTSTART")));
    }

    #[test]
    fn exporta_todo_el_dia_exdate_y_prioridades() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let mut all_day = event_input(&calendar);
        all_day.title = "Serie diaria".into();
        all_day.all_day = true;
        all_day.start = "2026-12-14".into();
        all_day.end = "2026-12-15".into();
        all_day.rrule = Some("FREQ=DAILY;COUNT=3".into());
        let event = service::create_event(&mut conn, &all_day).expect("evento");
        service::delete_event_occurrence(&mut conn, &event.id, "2026-12-15").expect("exdate");
        let mut moved = all_day.clone();
        moved.title = "Movida todo el día".into();
        moved.start = "2026-12-16".into();
        moved.end = "2026-12-17".into();
        service::update_event_occurrence(&mut conn, &event.id, "2026-12-16", &moved)
            .expect("override todo el día");

        let mut priority_one = task_input(&calendar);
        priority_one.title = "Prioridad baja".into();
        priority_one.priority = 1;
        service::create_task(&mut conn, &priority_one).expect("tarea 1");
        let mut priority_two = task_input(&calendar);
        priority_two.title = "Prioridad media".into();
        priority_two.priority = 2;
        priority_two.status = "completed".into();
        service::create_task(&mut conn, &priority_two).expect("tarea 2");
        let mut cancelled = task_input(&calendar);
        cancelled.title = "Cancelada".into();
        cancelled.priority = 0;
        cancelled.status = "cancelled".into();
        service::create_task(&mut conn, &cancelled).expect("tarea 3");

        let exported = export_ics(&conn, &calendar, "America/Mexico_City").expect("exportar");
        assert!(exported.contains("EXDATE;VALUE=DATE:20261215"));
        assert!(exported.contains("RECURRENCE-ID;VALUE=DATE:20261216"));
        assert!(exported.contains("PRIORITY:9"));
        assert!(exported.contains("PRIORITY:5"));
        assert!(exported.contains("STATUS:COMPLETED"));
        assert!(exported.contains("STATUS:CANCELLED"));
        assert!(exported.contains("RRULE:FREQ=DAILY;COUNT=3"));
    }

    #[test]
    fn recurrencia_id_usa_la_zona_del_maestro() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:tz-series\r\nDTSTART;TZID=America/Mexico_City:20261214T100000\r\nDTEND;TZID=America/Mexico_City:20261214T110000\r\nSUMMARY:Serie\r\nRRULE:FREQ=DAILY;COUNT=2\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:tz-series\r\nRECURRENCE-ID;TZID=America/Mexico_City:20261215T100000\r\nDTSTART;TZID=Europe/Madrid:20261215T170000\r\nDTEND;TZID=Europe/Madrid:20261215T180000\r\nSUMMARY:Madrid\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        let madrid = events
            .iter()
            .find(|event| event.title == "Madrid")
            .expect("excepción");
        assert_eq!(madrid.start_local, "2026-12-15T17:00:00");
        assert_eq!(madrid.occurrence_id, "2026-12-15T10:00:00");
    }

    #[test]
    fn una_excepcion_invalida_no_aborta_la_importacion() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:serie-valida\r\nDTSTART;TZID=America/Mexico_City:20261214T100000\r\nDTEND;TZID=America/Mexico_City:20261214T110000\r\nSUMMARY:Serie\r\nRRULE:FREQ=DAILY;COUNT=2\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:serie-valida\r\nRECURRENCE-ID;TZID=Marte/Olympus:20261215T100000\r\nDTSTART;TZID=America/Mexico_City:20261215T120000\r\nDTEND;TZID=America/Mexico_City:20261215T130000\r\nSUMMARY:Excepción mala\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:evento-valido\r\nDTSTART:20261216T160000Z\r\nDTEND:20261216T170000Z\r\nSUMMARY:Válido\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report =
            import_ics(&mut conn, ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 2);
        assert_eq!(report.skipped, 1);
        assert!(report.errors[0].contains("excepción"));
        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        assert!(events.iter().any(|event| event.title == "Válido"));
    }

    #[test]
    fn importa_duracion_y_trunca_campos_largos() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let long_title = "T".repeat(300);
        let long_description = "D".repeat(5000);
        let ics = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:duracion-dias\r\nDTSTART;VALUE=DATE:20261214\r\nDURATION:P3D\r\nSUMMARY:{long_title}\r\nDESCRIPTION:{long_description}\r\nURL:mailto:persona@example.com\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:duracion-horas\r\nDTSTART;TZID=America/Mexico_City:20261215T100000\r\nDURATION:PT2H\r\nSUMMARY:Horas\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:duracion-minutos\r\nDTSTART;TZID=America/Mexico_City:20261216T100000\r\nDURATION:PT1H30M\r\nSUMMARY:Minutos\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:tarea-larga\r\nSUMMARY:{long_title}\r\nDESCRIPTION:{long_description}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"
        );

        let report =
            import_ics(&mut conn, &ics, &calendar, "America/Mexico_City").expect("importar");
        assert_eq!(report.events_created, 3, "{report:?}");
        assert_eq!(report.tasks_created, 1);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let events = service::list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        let days = events
            .iter()
            .find(|event| event.title.chars().count() == 200 && event.all_day)
            .expect("evento de días");
        assert_eq!(days.end_local, "2026-12-17");
        assert_eq!(days.description.chars().count(), 4000);
        assert!(days.url.is_empty());
        let hours = events
            .iter()
            .find(|event| event.title == "Horas")
            .expect("evento de horas");
        assert_eq!(hours.end_local, "2026-12-15T12:00:00");
        let minutes = events
            .iter()
            .find(|event| event.title == "Minutos")
            .expect("evento de minutos");
        assert_eq!(minutes.end_local, "2026-12-16T11:30:00");

        let tasks = service::list_tasks(&conn).expect("tareas");
        assert_eq!(tasks[0].title.chars().count(), 200);
        assert_eq!(tasks[0].description.chars().count(), 4000);
    }

    #[test]
    fn rechaza_duracion_invalida() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:duracion-mala\r\nDTSTART:20261214T100000Z\r\nDURATION:PXX\r\nSUMMARY:Mala\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let report = import_ics(&mut conn, ics, &calendar, "UTC").expect("importar");
        assert_eq!(report.events_created, 0);
        assert_eq!(report.skipped, 1);
        assert!(report.errors[0].contains("DURATION"));
    }

    #[test]
    fn importa_horas_ambiguas_y_rechaza_huecos_dst() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:dst-ambiguo\r\nDTSTART;TZID=America/New_York:20261101T013000\r\nDTEND;TZID=America/New_York:20261101T023000\r\nSUMMARY:Ambiguo\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:dst-hueco\r\nDTSTART;TZID=America/New_York:20260308T023000\r\nDTEND;TZID=America/New_York:20260308T033000\r\nSUMMARY:Hueco\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report = import_ics(&mut conn, ics, &calendar, "America/New_York").expect("importar");
        assert_eq!(report.events_created, 1);
        assert_eq!(report.skipped, 1);
        assert!(report.errors[0].contains("hueco"));
    }

    #[test]
    fn rechaza_archivos_corruptos_y_calendarios_inexistentes() {
        let mut conn = onboarded();
        let calendar = calendar_id(&conn);
        assert!(matches!(
            import_ics(&mut conn, "esto no es un calendario", &calendar, "UTC"),
            Err(ServiceError::InvalidIcs(_))
        ));
        assert!(matches!(
            import_ics(
                &mut conn,
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n",
                "no-existe",
                "UTC"
            ),
            Err(ServiceError::CalendarNotFound)
        ));
    }
}
