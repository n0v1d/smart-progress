import { useEffect, useState } from "react";

/* The colour the app is drawn with. A choice of this computer, like its
   light or dark setting; "emerald" needs no attribute. */
export const PALETTES = ["emerald", "ocean", "ember", "graphite"] as const;
export type Palette = (typeof PALETTES)[number];

const KEY = "momentum.palette";

const saved = (): Palette => PALETTES.find((p) => p === localStorage.getItem(KEY)) ?? "emerald";

export function applyPalette(palette: Palette = saved()) {
  if (palette === "emerald") document.documentElement.removeAttribute("data-palette");
  else document.documentElement.setAttribute("data-palette", palette);
}

export function usePalette() {
  const [palette, setPalette] = useState(saved);
  useEffect(() => {
    localStorage.setItem(KEY, palette);
    applyPalette(palette);
  }, [palette]);
  return [palette, setPalette] as const;
}
