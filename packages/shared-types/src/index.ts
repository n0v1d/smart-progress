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

export * from "./forms";
export * from "./server-address";
