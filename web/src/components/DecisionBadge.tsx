import { Badge } from "@/components/ui/badge";
import { cn } from "cn";

type DecisionTone = "execute" | "confirm" | "clarify" | "reject" | "chat" | "error" | "other";

function toneOf(decision: string): DecisionTone {
  switch (decision.toLowerCase()) {
    case "execute":
      return "execute";
    case "confirm":
      return "confirm";
    case "clarify":
      return "clarify";
    case "reject":
      return "reject";
    case "chat":
    case "chat_data_external":
      return "chat";
    case "error":
      return "error";
    default:
      return "other";
  }
}

export function DecisionBadge({
  decision,
  label,
  className,
}: {
  decision: string;
  label?: string;
  className?: string;
}) {
  const tone = toneOf(decision);
  return (
    <Badge
      variant="outline"
      className={cn("decision-badge", `decision-${tone}`, className)}
    >
      <span className="decision-dot" aria-hidden="true" />
      {label || decision}
    </Badge>
  );
}
