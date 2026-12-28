import type { components, paths } from "./schema";

export type { components, paths };
export type Meta = components["schemas"]["Meta"];
export type Problem = components["schemas"]["Problem"];
export type User = components["schemas"]["User"];
export type Device = components["schemas"]["Device"];
export type UpdateMe = components["schemas"]["UpdateMe"];

export * from "./forms";
export * from "./server-address";
