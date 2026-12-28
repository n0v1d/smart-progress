import { cn } from "@momentum/ui";
import { NavLink, Outlet } from "react-router";

/** Related screens behind one place in the sidebar. */
export function Sections({
  label,
  items,
}: {
  label: string;
  items: { path: string; label: string }[];
}) {
  return (
    <div className="flex flex-col gap-6">
      <nav aria-label={label} className="flex gap-1 self-start rounded-full bg-sunken p-1">
        {items.map((item) => (
          <NavLink
            key={item.path}
            to={item.path}
            end
            className={({ isActive }) =>
              cn(
                "cursor-default rounded-full px-4 py-1.5 font-medium transition-colors focus-visible:outline-2 focus-visible:outline-primary",
                isActive ? "bg-surface text-text shadow-sm" : "text-muted hover:text-text",
              )
            }
          >
            {item.label}
          </NavLink>
        ))}
      </nav>
      <div>
        <Outlet />
      </div>
    </div>
  );
}
