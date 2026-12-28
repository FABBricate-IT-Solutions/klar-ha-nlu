import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AssistLanguageChecks, toggleAssistLanguage } from "../src/components/AssistLanguageChecks";
import type { SearchOption } from "../src/components/SearchSelect";

const OPTIONS: SearchOption[] = [
  { value: "de", label: "Deutsch", hint: "de · Referenz", flag: "🇩🇪" },
  { value: "en", label: "English", hint: "en · Referenz", flag: "🇬🇧" },
  { value: "fr", label: "Français", hint: "fr · Beta", flag: "🇫🇷" },
];

describe("AssistLanguageChecks", () => {
  it("keeps at least one pack selected when unchecking the last one", () => {
    expect(toggleAssistLanguage(["de"], "de", false)).toEqual(["de"]);
    expect(toggleAssistLanguage(["de", "fr"], "fr", false)).toEqual(["de"]);
    expect(toggleAssistLanguage(["de"], "fr", true)).toEqual(["de", "fr"]);
  });

  it("filters packs by name, code, and hint and shows empty state when nothing matches", async () => {
    const user = userEvent.setup();
    render(
      <AssistLanguageChecks
        label="Gewählte Packs"
        searchPlaceholder="Sprache suchen"
        emptyLabel="Keine Sprache gefunden"
        removeLabel="Entfernen"
        options={OPTIONS}
        selected={["de"]}
        onChange={() => undefined}
      />,
    );

    const search = screen.getByRole("searchbox", { name: "Sprache suchen" });
    await user.type(search, "fr");
    expect(screen.getByRole("checkbox", { name: "Français" })).toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: "English" })).not.toBeInTheDocument();

    await user.clear(search);
    await user.type(search, "zzzz");
    expect(screen.getByText("Keine Sprache gefunden")).toBeInTheDocument();
  });

  it("hides chip remove button when only one pack is selected and removes when multiple are selected", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { rerender } = render(
      <AssistLanguageChecks
        label="Gewählte Packs"
        searchPlaceholder="Sprache suchen"
        removeLabel="Entfernen"
        options={OPTIONS}
        selected={["de"]}
        onChange={onChange}
      />,
    );

    expect(screen.queryByRole("button", { name: "Entfernen Deutsch" })).not.toBeInTheDocument();

    rerender(
      <AssistLanguageChecks
        label="Gewählte Packs"
        searchPlaceholder="Sprache suchen"
        removeLabel="Entfernen"
        options={OPTIONS}
        selected={["de", "fr"]}
        onChange={onChange}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Entfernen Français" }));
    expect(onChange).toHaveBeenCalledWith(["de"]);
  });
});
