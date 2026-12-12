import type { ReactNode } from "react";
import {
  inlineText,
  parseInline,
  parseReleaseNotes,
  type Block,
  type Inline,
} from "@/lib/changelog";

function renderInline(nodes: Inline[]): ReactNode[] {
  return nodes.map((node, i) => {
    switch (node.type) {
      case "text":
        return node.text;
      case "code":
        return (
          <code key={i} className="rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]">
            {node.text}
          </code>
        );
      case "strong":
        return <strong key={i}>{renderInline(node.children)}</strong>;
      case "link":
        return (
          <a key={i} href={node.href} className="text-brand underline underline-offset-4">
            {renderInline(node.children)}
          </a>
        );
    }
  });
}

const headingClass: Record<number, string> = {
  3: "text-lg font-semibold",
  4: "text-base font-semibold",
  5: "text-sm font-semibold",
  6: "text-sm font-semibold",
};

function renderBlock(block: Block, key: number, shift: number): ReactNode {
  switch (block.type) {
    case "heading": {
      const level = Math.min(6, block.level + shift);
      const Tag = `h${level}` as "h3" | "h4" | "h5" | "h6";
      return (
        <Tag key={key} className={headingClass[level] ?? headingClass[6]}>
          {renderInline(block.children)}
        </Tag>
      );
    }
    case "list": {
      const Tag = block.ordered ? "ol" : "ul";
      return (
        <Tag
          key={key}
          className={block.ordered ? "list-decimal space-y-1 pl-6" : "list-disc space-y-1 pl-6"}
        >
          {block.items.map((item, i) => (
            <li key={i}>{renderInline(item)}</li>
          ))}
        </Tag>
      );
    }
    case "paragraph":
      return <p key={key}>{renderInline(block.children)}</p>;
  }
}

/** Inline Markdown (`**bold**`, `code`, links) as React elements. */
export function Rich({ text }: { text: string }) {
  return <>{renderInline(parseInline(text))}</>;
}

/**
 * Release notes from GitHub, rendered as plain elements (never as HTML). Headings are
 * shifted so the biggest one becomes `minLevel`, keeping the page's heading order; a
 * first heading that only repeats the release title is dropped.
 */
export function Markdown({
  markdown,
  title,
  minLevel = 3,
}: {
  markdown: string;
  title?: string;
  minLevel?: number;
}) {
  let blocks = parseReleaseNotes(markdown);
  const first = blocks[0];
  if (
    title &&
    first?.type === "heading" &&
    inlineText(first.children).trim().toLowerCase() === title.trim().toLowerCase()
  ) {
    blocks = blocks.slice(1);
  }
  const levels = blocks.flatMap((b) => (b.type === "heading" ? [b.level] : []));
  const shift = levels.length ? minLevel - Math.min(...levels) : 0;
  if (blocks.length === 0) {
    return <p className="text-muted-foreground">No release notes.</p>;
  }
  return (
    <div className="space-y-3 text-sm leading-relaxed">
      {blocks.map((b, i) => renderBlock(b, i, shift))}
    </div>
  );
}
