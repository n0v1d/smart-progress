import { z } from "zod";

/**
 * Form validation only. Which addresses are allowed is decided by the Rust core,
 * so those rules are not repeated here.
 */
export const serverAddressSchema = z.object({
  url: z.string().trim().min(1, "Enter your server's address.").max(2048, "That is too long."),
  allowInsecure: z.boolean(),
});

export type ServerAddress = z.infer<typeof serverAddressSchema>;
