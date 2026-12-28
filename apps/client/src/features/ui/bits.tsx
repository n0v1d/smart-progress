import { Button, cn } from "@momentum/ui";
import { Flame, type LucideIcon } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

/** A small fact as an icon and a number. The words are for hovering and screen readers. */
export function Chip({
  icon: Icon,
  value,
  label,
  className,
}: {
  icon: LucideIcon;
  value: ReactNode;
  label: string;
  className?: string;
}) {
  return (
    <span
      title={label}
      className={cn(
        "inline-flex items-center gap-1 rounded-full bg-sunken px-2 py-0.5 text-xs tabular-nums",
        className,
      )}
    >
      <Icon aria-hidden className="size-3.5" />
      <span aria-hidden>{value}</span>
      <span className="sr-only">{label}</span>
    </span>
  );
}

export function Streak({ current, unit }: { current: number; unit: string }) {
  const word = unit === "weeks" ? "week" : "day";
  return (
    <Chip
      icon={Flame}
      value={current}
      label={`${current}-${word} streak`}
      className="text-warning"
    />
  );
}

export const ROUND = "size-10 rounded-full p-0";

/** A round button that is only an icon; its name shows on hover. */
export function IconButton({
  label,
  className,
  variant = "secondary",
  ...props
}: ComponentProps<typeof Button> & { label: string }) {
  return (
    <Button
      aria-label={label}
      title={label}
      variant={variant}
      className={cn(ROUND, "relative", className)}
      {...props}
    />
  );
}

/** Nothing to show yet: a picture, a few words and, usually, what to do about it. */
export function Empty({
  icon: Icon,
  title,
  children,
}: {
  icon: LucideIcon;
  title: string;
  children?: ReactNode;
}) {
  return (
    <div className="rise flex flex-col items-center gap-3 py-12 text-center">
      <span className="grid size-16 place-items-center rounded-full bg-sunken text-primary">
        <Icon className="size-7" />
      </span>
      <p className="font-medium">{title}</p>
      {children}
    </div>
  );
}
