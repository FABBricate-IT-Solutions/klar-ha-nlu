import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { RbacSettingsTab } from "../src/components/rbac/RbacSettingsTab";
import type { RbacBundleOut } from "../src/components/rbac/rbacTypes";
import { api } from "../src/api";
import { de } from "../src/i18n/de";

function sampleBundle(): RbacBundleOut {
  return {
    config: {
      schema_version: 1,
      enabled: true,
      default_role_id: "user",
      unknown_speaker_role_id: "user",
      roles: [
        {
          id: "user",
          name: "User",
          description: "Standardrolle mit vollen Rechten.",
          color: "#4F8A6E",
          icon: "user-check",
          builtin: true,
          permissions: {
            capabilities: {
              "voice.control": true,
              "voice.read_status": true,
              "ai.chat": true,
              "admin.settings": true,
              "admin.rbac": true,
            },
            default_domain: "allow",
            domains: {},
            default_area: "allow",
            areas: {},
            floors: {},
            intents: {},
            entities: {},
            schedule: null,
          },
        },
      ],
      groups: [],
      user_bindings: [],
    },
    people: [
      {
        id: "p-lars",
        name: "Lars",
        color: "#4F8A6E",
        has_voice: true,
        person_entity: "person.lars",
        direct_role_ids: [],
        group_ids: [],
        effective_roles: [{ id: "user", name: "User", color: "#4F8A6E", via: "default" }],
      },
    ],
    unknown_speaker_roles: [{ id: "user", name: "User", color: "#4F8A6E", via: "unknown_speaker" }],
    catalog: {
      capabilities: [
        { id: "voice.control", group: "voice", label_de: "Sprachsteuerung nutzen", label_en: "Use voice control", desc_de: "Geräte steuern", desc_en: "Control devices" },
        { id: "voice.read_status", group: "voice", label_de: "Status & Sensoren abfragen", label_en: "Query status", desc_de: "Status abfragen", desc_en: "Read status" },
        { id: "ai.chat", group: "ai", label_de: "KI-Chat & Fallback-LLM", label_en: "AI chat", desc_de: "Chat nutzen", desc_en: "Use chat" },
        { id: "admin.settings", group: "admin", label_de: "Engine & Einstellungen", label_en: "Settings", desc_de: "Einstellungen ändern", desc_en: "Change settings" },
        { id: "admin.rbac", group: "admin", label_de: "Rollen, Gruppen & Zugriff", label_en: "RBAC", desc_de: "RBAC verwalten", desc_en: "Manage RBAC" },
      ],
      domains: [
        { domain: "light", count: 8 },
        { domain: "lock", count: 1 },
        { domain: "climate", count: 2 },
      ],
      areas: [{ area_id: "wohnzimmer", name: "Wohnzimmer", aliases: [] }],
      floors: [],
      entities: [{ entity_id: "lock.haustuer", name: "Haustür", domain: "lock", area: "wohnzimmer", aliases: [], tags: [] }],
      intents: ["HassTurnOn", "HassTurnOff", "HassGetState"],
    },
  };
}

describe("RBAC Settings Studio", () => {
  it("loads the built-in User role, creates custom roles from templates, assigns groups & people, and saves", async () => {
    const bundle = sampleBundle();
    const getSpy = vi.spyOn(api, "rbac").mockResolvedValue(bundle);
    const saveSpy = vi.spyOn(api, "saveRbac").mockImplementation(async (cfg) => ({ ...bundle, config: cfg }));

    render(<RbacSettingsTab t={de} locale="de" />);

    await waitFor(() => {
      expect((screen.getByLabelText("Rollenname") as HTMLInputElement).value).toBe("User");
    });

    // Create custom role from quick template ("+ Kind")
    fireEvent.click(screen.getByRole("button", { name: /\+ Kind/i }));
    expect((screen.getByLabelText("Rollenname") as HTMLInputElement).value).toBe("Kind");

    // Switch to Groups tab and add "Kinder" group
    fireEvent.click(screen.getByRole("tab", { name: /Gruppen/i }));
    fireEvent.click(screen.getByRole("button", { name: /\+ Kinder/i }));
    expect(screen.getByDisplayValue("Kinder")).toBeTruthy();

    // Switch to People tab and see Lars with effective role
    fireEvent.click(screen.getByRole("tab", { name: /Personen/i }));
    expect(screen.getByText("Lars")).toBeTruthy();

    // Save policies
    const saveButtons = screen.getAllByRole("button", { name: /Richtlinien speichern/i });
    fireEvent.click(saveButtons[0]!);

    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledTimes(1);
    });
    const savedCfg = saveSpy.mock.calls[0]![0];
    expect(savedCfg.roles.map((r) => r.id)).toEqual(["user", "kind"]);
    expect(savedCfg.groups.map((g) => g.id)).toEqual(["kinder"]);

    getSpy.mockRestore();
    saveSpy.mockRestore();
  });
});
