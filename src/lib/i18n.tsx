import { createContext, useContext, useMemo, type ReactNode } from "react";

export type Language = "es" | "en";

const EN: Record<string, string> = {
  "Preparando Tempora…": "Preparing Tempora…",
  "No se pudo abrir Tempora": "Tempora could not start",
  Reintentar: "Retry",
  "Ocurrió un error inesperado.": "An unexpected error occurred.",

  "Configura Tempora": "Set up Tempora",
  "Todo se guarda en este dispositivo. No hay cuentas ni nube.":
    "Everything is stored on this device. No accounts, no cloud.",
  "Zona horaria": "Time zone",
  "Ejemplo: America/Mexico_City, Europe/Madrid.": "Example: America/Mexico_City, Europe/Madrid.",
  "Primer día de la semana": "First day of the week",
  Domingo: "Sunday",
  Lunes: "Monday",
  Martes: "Tuesday",
  Miércoles: "Wednesday",
  Jueves: "Thursday",
  Viernes: "Friday",
  Sábado: "Saturday",
  "Guardando…": "Saving…",
  Empezar: "Get started",

  Nombre: "Name",
  Color: "Color",
  Cancelar: "Cancel",
  "Crear calendario": "Create calendar",
  "Guardar cambios": "Save changes",

  "F5 · Portabilidad": "F5 · Portability",
  "Nuevo evento": "New event",
  Calendarios: "Calendars",
  "Mostrar {name}": "Show {name}",
  "Editar {name}": "Edit {name}",
  "Eliminar {name}": "Delete {name}",
  "Confirmar eliminación de {name}": "Confirm deletion of {name}",
  "Nuevo calendario": "New calendar",
  Editar: "Edit",
  Eliminar: "Delete",
  Predeterminado: "Default",
  "¿Eliminar «{name}»?": "Delete “{name}”?",
  Sí: "Yes",
  No: "No",
  "{count} de 50 calendarios. La visibilidad se guarda al instante.":
    "{count} of 50 calendars. Visibility is saved instantly.",
  "Atajos:": "Shortcuts:",
  "nuevo evento": "new event",
  hoy: "today",
  "buscar.": "search.",
  Tareas: "Tasks",
  "Nueva tarea": "New task",
  "Mostrar terminadas": "Show finished",
  "No hay tareas pendientes.": "No pending tasks.",
  "Lista de tareas": "Task list",
  "No hay tareas.": "No tasks.",
  "Cargando tareas…": "Loading tasks…",
  "No se pudieron cargar las tareas:": "Could not load tasks:",
  "No se pudo actualizar la tarea:": "Could not update the task:",
  "No se pudieron cargar los eventos:": "Could not load events:",
  "No se pudo mover el evento:": "Could not move the event:",
  "Todos los calendarios están ocultos; activa alguno para ver sus eventos.":
    "All calendars are hidden; enable one to see its events.",
  "Cargando calendario…": "Loading calendar…",
  "Tarea cancelada: {name}": "Cancelled task: {name}",
  "Completar {name}": "Complete {name}",
  "Reabrir {name}": "Reopen {name}",
  "Atrasada · {date}": "Overdue · {date}",
  "Prioridad {priority}": "Priority {priority}",
  Baja: "Low",
  Media: "Medium",
  Alta: "High",
  Cancelada: "Cancelled",

  Buscar: "Search",
  "Buscar eventos y tareas…": "Search events and tasks…",
  "Panel de búsqueda": "Search panel",
  "Filtrar por calendario": "Filter by calendar",
  Calendario: "Calendar",
  Todos: "All",
  Desde: "From",
  Hasta: "To",
  "Completa «Desde» y «Hasta» para filtrar.": "Fill in From and To to filter.",
  "Buscando…": "Searching…",
  "No se pudo buscar:": "Search failed:",
  "Sin resultados.": "No results.",
  Eventos: "Events",
  "Eventos encontrados": "Events found",
  "Tareas encontradas": "Tasks found",
  Serie: "Series",
  "Vence {date}": "Due {date}",
  "Sin vencimiento": "No due date",
  Pendiente: "Pending",
  Completada: "Completed",
  "Cerrar búsqueda": "Close search",
  "Añadir búsqueda": "Add search",

  "Editar evento": "Edit event",
  Cerrar: "Close",
  Título: "Title",
  Estado: "Status",
  Confirmado: "Confirmed",
  Tentativo: "Tentative",
  Cancelado: "Cancelled",
  Recurrencia: "Repeat",
  "No se repite": "Does not repeat",
  Diario: "Daily",
  Semanal: "Weekly",
  Mensual: "Monthly",
  Anual: "Yearly",
  Personalizada: "Custom",
  "Aplicar cambios a": "Apply changes to",
  "Solo esta vez": "This occurrence only",
  "Todas las ocurrencias": "All occurrences",
  "Todo el día": "All day",
  Inicio: "Start",
  Fin: "End",
  "El día de fin no se incluye.": "The end day is not included.",
  "Zona horaria del evento": "Event time zone",
  Ubicación: "Location",
  URL: "URL",
  Descripción: "Description",
  "Guardar evento": "Save event",
  "¿Eliminar esta ocurrencia?": "Delete this occurrence?",
  "¿Eliminar toda la serie?": "Delete the whole series?",
  "Editar tarea": "Edit task",
  Vencimiento: "Due date",
  Prioridad: "Priority",
  "Sin prioridad": "No priority",
  "Guardar tarea": "Save task",
  "¿Eliminar la tarea?": "Delete the task?",

  Ajustes: "Settings",
  Idioma: "Language",
  Español: "Spanish",
  "Formato de hora": "Time format",
  Tema: "Theme",
  Oscuro: "Dark",
  Claro: "Light",
  Sistema: "System",
  "Calendario predeterminado": "Default calendar",
  "Guardar ajustes": "Save settings",
  "Copias de seguridad": "Backups",
  "Crear copia": "Create backup",
  Restaurar: "Restore",
  "¿Restaurar esta copia? Se reemplazarán los datos actuales.":
    "Restore this backup? Current data will be replaced.",
  "No hay copias todavía.": "No backups yet.",
  "Importar ICS": "Import ICS",
  "Exportar ICS": "Export ICS",
  "Importar y exportar": "Import and export",
  "El archivo se importará en el calendario seleccionado.":
    "The file will be imported into the selected calendar.",
  "Importación completada": "Import complete",
  "Exportación completada": "Export complete",
  "No se pudo importar el archivo.": "Could not import the file.",
  "No se pudo exportar el archivo.": "Could not export the file.",
  "Los ajustes se guardaron.": "Settings saved.",
  "Se restauró la copia de seguridad.": "Backup restored.",
  eventos: "events",
  tareas: "tasks",
  omitidos: "skipped",
  Tamaño: "Size",
  Fecha: "Date",
  "No se pudieron cargar las copias.": "Could not load backups.",
};

type Vars = Record<string, string | number>;
const I18nContext = createContext<{
  language: Language;
  t: (text: string, vars?: Vars) => string;
}>({
  language: "es",
  t: (text, vars) => translate("es", text, vars),
});

export function translate(language: Language, text: string, vars: Vars = {}): string {
  const template = language === "en" ? (EN[text] ?? text) : text;
  return template.replace(/\{(\w+)\}/g, (_, key: string) => String(vars[key] ?? `{${key}}`));
}

export function I18nProvider({ children, language }: { children: ReactNode; language: Language }) {
  const value = useMemo(
    () => ({
      language,
      t: (text: string, vars?: Vars) => translate(language, text, vars),
    }),
    [language],
  );
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n() {
  return useContext(I18nContext);
}
