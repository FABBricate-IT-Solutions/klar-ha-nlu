import { CheckIcon, CopyIcon } from "lucide-react";
import { useState, type ReactNode } from "react";
import { lotseCopy } from "./lotseCopy";

function inline(text: string): ReactNode[] {
  const chunks = text.split(/(\*\*[^*]+\*\*|`[^`]+`|\*[^*\s][^*]*\*)/g);
  return chunks.map((chunk, index) => {
    if (chunk.startsWith("**") && chunk.endsWith("**") && chunk.length > 4) {
      return <strong key={index}>{chunk.slice(2, -2)}</strong>;
    }
    if (chunk.startsWith("`") && chunk.endsWith("`") && chunk.length > 2) {
      return <code key={index}>{chunk.slice(1, -1)}</code>;
    }
    if (chunk.startsWith("*") && chunk.endsWith("*") && chunk.length > 2 && !chunk.startsWith("**")) {
      return <em key={index}>{chunk.slice(1, -1)}</em>;
    }
    return <span key={index}>{chunk}</span>;
  });
}

function CodeFence({ lang, code, locale }: { lang: string; code: string; locale?: string }) {
  const [copied, setCopied] = useState(false);
  const copy = lotseCopy(locale);
  const onCopy = () => {
    if (!navigator.clipboard) return;
    void navigator.clipboard.writeText(code).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    }).catch(() => undefined);
  };
  return (
    <div className="lotse-code-block">
      <div className="lotse-code-head">
        <span>{lang || "code"}</span>
        <button type="button" className="lotse-code-copy" onClick={onCopy}>
          {copied ? <CheckIcon className="size-3.5" /> : <CopyIcon className="size-3.5" />}
          {copied ? copy.copied : copy.copy}
        </button>
      </div>
      <pre><code>{code}</code></pre>
    </div>
  );
}

type Block =
  | { kind: "code"; lang: string; code: string }
  | { kind: "heading"; level: number; text: string }
  | { kind: "ul"; items: string[] }
  | { kind: "ol"; items: string[] }
  | { kind: "quote"; lines: string[] }
  | { kind: "p"; lines: string[] };

function parseBlocks(raw: string): Block[] {
  const lines = raw.replaceAll("\r\n", "\n").split("\n");
  const blocks: Block[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i] ?? "";
    const trimmed = line.trim();
    if (!trimmed) {
      i += 1;
      continue;
    }
    const fence = trimmed.match(/^```([a-zA-Z0-9_-]*)$/);
    if (fence) {
      const lang = fence[1] || "";
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !(lines[i] ?? "").trim().startsWith("```")) {
        codeLines.push(lines[i] ?? "");
        i += 1;
      }
      if (i < lines.length) i += 1;
      blocks.push({ kind: "code", lang, code: codeLines.join("\n") });
      continue;
    }
    const heading = trimmed.match(/^(#{1,3})\s+(.*)$/);
    if (heading) {
      blocks.push({ kind: "heading", level: heading[1]?.length || 2, text: heading[2] || "" });
      i += 1;
      continue;
    }
    if (/^\s*[-*•]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i] ?? "")) {
        items.push((lines[i] ?? "").replace(/^\s*[-*•]\s+/, ""));
        i += 1;
      }
      blocks.push({ kind: "ul", items });
      continue;
    }
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i] ?? "")) {
        items.push((lines[i] ?? "").replace(/^\s*\d+\.\s+/, ""));
        i += 1;
      }
      blocks.push({ kind: "ol", items });
      continue;
    }
    if (trimmed.startsWith(">")) {
      const quoteLines: string[] = [];
      while (i < lines.length && (lines[i] ?? "").trim().startsWith(">")) {
        quoteLines.push((lines[i] ?? "").trim().replace(/^>\s?/, ""));
        i += 1;
      }
      blocks.push({ kind: "quote", lines: quoteLines });
      continue;
    }
    const para: string[] = [];
    while (
      i < lines.length
      && (lines[i] ?? "").trim() !== ""
      && !(lines[i] ?? "").trim().startsWith("```")
      && !/^(#{1,3})\s+/.test((lines[i] ?? "").trim())
      && !/^\s*(?:[-*•]|\d+\.)\s+/.test(lines[i] ?? "")
      && !(lines[i] ?? "").trim().startsWith(">")
    ) {
      para.push(lines[i] ?? "");
      i += 1;
    }
    blocks.push({ kind: "p", lines: para });
  }
  return blocks;
}

export function LotseMarkdown({ text, locale }: { text: string; locale?: string }) {
  if (!text.trim()) return null;
  const blocks = parseBlocks(text);
  return (
    <div className="trainer-md">
      {blocks.map((block, index) => {
        switch (block.kind) {
          case "code":
            return <CodeFence key={index} lang={block.lang} code={block.code} locale={locale} />;
          case "heading":
            return <p className="trainer-md-head" key={index}>{inline(block.text)}</p>;
          case "ul":
            return (
              <ul className="trainer-md-list" key={index}>
                {block.items.map((item, row) => <li key={`${index}-${row}`}>{inline(item)}</li>)}
              </ul>
            );
          case "ol":
            return (
              <ol className="trainer-md-list lotse-md-ol" key={index}>
                {block.items.map((item, row) => <li key={`${index}-${row}`}>{inline(item)}</li>)}
              </ol>
            );
          case "quote":
            return (
              <blockquote className="lotse-md-quote" key={index}>
                {inline(block.lines.join(" "))}
              </blockquote>
            );
          case "p":
            return <p key={index}>{inline(block.lines.join(" "))}</p>;
          default: {
            const _never: never = block;
            return _never;
          }
        }
      })}
    </div>
  );
}
