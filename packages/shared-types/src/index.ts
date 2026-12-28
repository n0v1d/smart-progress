import type { components, paths } from "./schema";

export type { components, paths };
export type Meta = components["schemas"]["Meta"];
export type Problem = components["schemas"]["Problem"];
export type User = components["schemas"]["User"];
export type Device = components["schemas"]["Device"];
export type UpdateMe = components["schemas"]["UpdateMe"];

export type Journey = components["schemas"]["Journey"];
export type Metric = components["schemas"]["Metric"];
export type ProgressEntry = components["schemas"]["ProgressEntry"];
export type JourneyInput = components["schemas"]["JourneyInput"];
export type NewEvent = components["schemas"]["NewEvent"];
export type TodayView = components["schemas"]["TodayView"];
export type TodayItem = components["schemas"]["TodayItem"];
export type DayOff = components["schemas"]["DayOff"];
export type Dashboard = components["schemas"]["Dashboard"];
export type Heatmap = components["schemas"]["Heatmap"];
export type HeatCell = components["schemas"]["HeatCell"];
export type DayView = components["schemas"]["DayView"];
export type Streak = components["schemas"]["Streak"];
export type Task = components["schemas"]["Task"];
export type TaskList = components["schemas"]["TaskList"];
export type TaskFields = components["schemas"]["TaskFields"];
export type Milestone = components["schemas"]["Milestone"];
export type MilestoneList = components["schemas"]["MilestoneList"];
export type MilestoneFields = components["schemas"]["MilestoneFields"];
export type Idea = components["schemas"]["Idea"];
export type IdeaFields = components["schemas"]["IdeaFields"];

export * from "./forms";
export * from "./server-address";
