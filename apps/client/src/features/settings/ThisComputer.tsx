import { cn } from "@momentum/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check } from "lucide-react";
import { ErrorNote } from "../../components";
import { type DesktopSettings, desktopSettings, saveDesktopSettings } from "../../lib/native";
import { PALETTES, usePalette } from "../ui/themes";
import { ROW } from "../ui/toggles";

const SWITCHES = [
  { key: "closeToTray", label: "Keep running when the window is closed" },
  { key: "launchAtStartup", label: "Open when this computer starts" },
  { key: "quickShortcut", label: "Open search from anywhere with ⌘/Ctrl + Shift + M" },
] as const;

/* Each swatch wears its own palette, whatever the app's current one is. */
const SWATCH = {
  emerald: "bg-[#0b7a55]",
  ocean: "bg-[#0369a1]",
  ember: "bg-[#b4470f]",
  graphite: "bg-[#30343a]",
};

/** Choices that belong to this computer rather than to the account. */
export function ThisComputer() {
  const [palette, setPalette] = usePalette();
  const client = useQueryClient();
  const key = ["desktop"];
  const settings = useQuery({
    queryKey: key,
    queryFn: desktopSettings,
    networkMode: "always",
    retry: false,
  });
  const save = useMutation({
    mutationFn: saveDesktopSettings,
    onSettled: () => client.invalidateQueries({ queryKey: key }),
    networkMode: "always",
  });
  const shown: DesktopSettings | null | undefined = save.isPending ? save.variables : settings.data;

  return (
    <div className="flex flex-col gap-8">
      <fieldset>
        <legend className="mb-3 font-semibold">Colour</legend>
        <div className="flex gap-3">
          {PALETTES.map((name) => (
            <label key={name} className="flex cursor-default flex-col items-center gap-1.5">
              <input
                type="radio"
                name="palette"
                className="peer sr-only"
                checked={palette === name}
                onChange={() => setPalette(name)}
              />
              <span
                className={cn(
                  "grid size-12 place-items-center rounded-full text-white transition peer-focus-visible:outline-2 peer-focus-visible:outline-primary hover:scale-110",
                  SWATCH[name],
                  palette === name && "ring-2 ring-text ring-offset-2 ring-offset-bg",
                )}
              >
                {palette === name && <Check className="size-5" />}
              </span>
              <span className="text-muted text-xs capitalize">{name}</span>
            </label>
          ))}
        </div>
      </fieldset>

      {shown && (
        <fieldset className="flex flex-col gap-3">
          <legend className="mb-3 font-semibold">Behaviour</legend>
          {SWITCHES.map(({ key: name, label }) => (
            <label key={name} className={ROW}>
              {label}
              <input
                type="checkbox"
                className="switch"
                checked={shown[name]}
                onChange={(event) => save.mutate({ ...shown, [name]: event.target.checked })}
              />
            </label>
          ))}
        </fieldset>
      )}
      <ErrorNote error={save.error} />
    </div>
  );
}
