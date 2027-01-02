import type { Messages } from "../i18n";
import type { RefineBand } from "../types";

export function refineBandLabel(band: RefineBand, t: Messages): string {
  switch (band) {
    case "status":
      return t.refineBandStatus;
    case "command":
      return t.refineBandCommand;
    case "prompt":
      return t.refineBandPrompt;
    case "reject":
      return t.refineBandReject;
    default: {
      const exhaustive: never = band;
      return exhaustive;
    }
  }
}
