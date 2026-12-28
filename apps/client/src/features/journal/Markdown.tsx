import { openUrl } from "@tauri-apps/plugin-opener";
import ReactMarkdown from "react-markdown";

/**
 * Notes as written. Raw HTML in them is shown as nothing at all, pictures from
 * elsewhere are never fetched, and links open in the browser.
 */
export function Markdown({ text }: { text: string }) {
  return (
    <div className="select-text break-words [&_blockquote]:border-border [&_blockquote]:border-l-2 [&_blockquote]:pl-3 [&_blockquote]:text-muted [&_code]:rounded-control [&_code]:bg-sunken [&_code]:px-1 [&_code]:font-mono [&_code]:text-xs [&_h1]:font-semibold [&_h2]:font-semibold [&_h3]:font-semibold [&_ol]:list-decimal [&_ol]:pl-5 [&_p]:my-1 [&_pre]:my-2 [&_pre]:overflow-x-auto [&_pre]:rounded-card [&_pre]:bg-sunken [&_pre]:p-3 [&_pre_code]:p-0 [&_ul]:list-disc [&_ul]:pl-5">
      <ReactMarkdown
        components={{
          a: ({ href, children }) =>
            href && /^https?:\/\//i.test(href) ? (
              <button
                type="button"
                title={href}
                className="cursor-default rounded-control text-primary hover:underline focus-visible:outline-2 focus-visible:outline-primary"
                onClick={() => void openUrl(href).catch(() => {})}
              >
                {children}
              </button>
            ) : (
              <span>{children}</span>
            ),
          img: ({ alt }) => <span className="text-muted">[{alt || "picture"}]</span>,
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
