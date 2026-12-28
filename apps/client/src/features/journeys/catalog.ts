/** The fixed choices a journey offers, and how they are worded. */
import type { Method } from "@momentum/shared-types";
import {
  Book,
  Code,
  Cpu,
  Dumbbell,
  GraduationCap,
  Heart,
  Languages,
  type LucideIcon,
  Music,
  PenLine,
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

export const METHOD_LABELS: Record<Method, string> = {
  count: "Count (videos, problems, lessons)",
  pages: "Pages of a book",
  time: "Time spent",
  habit: "A habit to repeat",
  percentage: "A percentage I set myself",
  custom: "My own unit",
  tasks: "A list of tasks",
  milestones: "Weighted milestones",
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
