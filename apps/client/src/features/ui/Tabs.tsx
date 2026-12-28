import { cn } from "@momentum/ui";
import { type KeyboardEvent, type ReactNode, useId, useState } from "react";

export interface Tab {
  name: string;
  content: ReactNode;
}

/** One thing at a time, instead of everything down one long page. */
export function Tabs({ label, tabs }: { label: string; tabs: Tab[] }) {
  const id = useId();
  const [chosen, setChosen] = useState(tabs[0]?.name);
  const at = Math.max(
    0,
    tabs.findIndex((t) => t.name === chosen),
  );

  function move(event: KeyboardEvent<HTMLDivElement>) {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = (at + step + tabs.length) % tabs.length;
    setChosen(tabs[next]?.name);
    event.currentTarget.querySelectorAll<HTMLElement>("[role=tab]")[next]?.focus();
  }

  return (
    <div className="flex flex-col gap-5">
      <div
        role="tablist"
        aria-label={label}
        onKeyDown={move}
        className="flex gap-1 self-start rounded-full bg-sunken p-1"
      >
        {tabs.map(({ name }, index) => (
          <button
            key={name}
            id={`${id}-tab-${index}`}
            type="button"
            role="tab"
            aria-selected={index === at}
            aria-controls={`${id}-panel`}
            tabIndex={index === at ? 0 : -1}
            onClick={() => setChosen(name)}
            className={cn(
              "cursor-default rounded-full px-4 py-1.5 font-medium transition-colors focus-visible:outline-2 focus-visible:outline-primary",
              index === at ? "bg-surface text-text shadow-sm" : "text-muted hover:text-text",
            )}
          >
            {name}
          </button>
        ))}
      </div>
      <div
        role="tabpanel"
        id={`${id}-panel`}
        aria-labelledby={`${id}-tab-${at}`}
        key={tabs[at]?.name}
        className="rise flex flex-col gap-6"
      >
        {tabs[at]?.content}
      </div>
    </div>
  );
}
