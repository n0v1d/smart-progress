/** The fixed choices a journey offers, and how they are worded. */
import type { Method } from "@momentum/shared-types";
import {
  Book,
  Clock,
  Code,
  Cpu,
  Dumbbell,
  Flag,
  GraduationCap,
  Hash,
  Heart,
  Languages,
  ListChecks,
  type LucideIcon,
  Music,
  PenLine,
  Percent,
  Repeat,
  Ruler,
  Target,
  Video,
  Wrench,
} from "lucide-react";
import type { CSSProperties } from "react";

export const ICONS: Record<string, LucideIcon> = {
  target: Target,
  book: Book,
  code: Code,
  video: Video,
  dumbbell: Dumbbell,
  "graduation-cap": GraduationCap,
  wrench: Wrench,
  cpu: Cpu,
  pen: PenLine,
  music: Music,
  languages: Languages,
  heart: Heart,
};

export const ACCENTS = [
  "indigo",
  "blue",
  "teal",
  "green",
  "amber",
  "orange",
  "rose",
  "violet",
] as const;

/** Makes `--accent` mean this journey's colour for everything inside. */
export const accentStyle = (accent: string) =>
  ({ "--accent": `var(--accent-${accent})` }) as CSSProperties;

export const METHOD_LABELS: Record<Method, { name: string; hint: string; icon: LucideIcon }> = {
  count: { name: "Count", hint: "Videos, problems, lessons", icon: Hash },
  pages: { name: "Pages", hint: "Pages of a book", icon: Book },
  time: { name: "Time", hint: "Time spent", icon: Clock },
  habit: { name: "Habit", hint: "Something to repeat", icon: Repeat },
  percentage: { name: "Percent", hint: "A percentage you set", icon: Percent },
  custom: { name: "Custom", hint: "Your own unit", icon: Ruler },
  tasks: { name: "Tasks", hint: "A list to tick off", icon: ListChecks },
  milestones: { name: "Milestones", hint: "Weighted stages", icon: Flag },
};

export const STATUS_LABELS: Record<string, string> = {
  idea: "Idea",
  planned: "Planned",
  active: "Active",
  paused: "Paused",
  completed: "Completed",
  archived: "Archived",
  discontinued: "Stopped",
};

/** What the button for moving to a status says. */
export function actionLabel(from: string, to: string): string {
  if (to === "active") {
    if (from === "paused") return "Resume";
    return from === "completed" ? "Reopen" : "Start";
  }
  return (
    {
      idea: "Move to ideas",
      planned: "Move to planned",
      paused: "Pause",
      completed: "Mark completed",
      archived: "Archive",
      discontinued: "Stop for good",
    }[to] ?? to
  );
}
