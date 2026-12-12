import { describe, expect, it } from "vitest";

import { translate } from "./i18n";

describe("i18n", () => {
  it("traduce las cadenas principales al inglés", () => {
    expect(translate("en", "Nuevo evento")).toBe("New event");
    expect(translate("en", "Ajustes")).toBe("Settings");
    expect(translate("en", "Atrasada · {date}", { date: "2026-12-01" })).toBe(
      "Overdue · 2026-12-01",
    );
  });

  it("mantiene el español y sustituye variables", () => {
    expect(translate("es", "Completar {name}", { name: "Pagar renta" })).toBe(
      "Completar Pagar renta",
    );
    expect(translate("es", "Nuevo evento")).toBe("Nuevo evento");
  });
});
