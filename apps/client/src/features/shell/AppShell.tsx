import type { User } from "@momentum/shared-types";
import { cn } from "@momentum/ui";
import {
  Award,
  BookOpen,
  History,
  LayoutDashboard,
  Lightbulb,
  MonitorSmartphone,
  Server,
  SlidersHorizontal,
  Sun,
  Target,
  Timer,
  UserRound,
} from "lucide-react";
import type { ReactNode } from "react";
import { MemoryRouter, Navigate, NavLink, Route, Routes } from "react-router";
import type { ServerConfig } from "../../lib/native";
import { ServerStatus } from "../connection/ServerStatus";
import { DashboardPage } from "../daily/DashboardPage";
import { TodayPage } from "../daily/TodayPage";
import { FocusPage } from "../focus/FocusPage";
import { TimerSync } from "../focus/TimerSync";
import { IdeasPage, StartIdeaPage } from "../ideas/IdeasPage";
import { JournalPage } from "../journal/JournalPage";
import { EditJourneyPage, JourneyPage, NewJourneyPage } from "../journeys/JourneyPage";
import { JourneysPage } from "../journeys/JourneysPage";
import { AchievementsPage } from "../progress/AchievementsPage";
import { Celebration } from "../progress/Celebration";
import { AccountPage } from "../settings/AccountPage";
import { DevicesPage } from "../settings/DevicesPage";
import { PreferencesEditor } from "../settings/PreferencesEditor";
import { TimelinePage } from "../timeline/TimelinePage";

interface Props {
  user: User;
  config: ServerConfig;
  /** Set while the server cannot be reached. */
  offline: string | undefined;
  onUser: (user: User) => void;
  onSignedOut: () => void;
  onDisconnected: () => void;
}

/** A section appears here only once the feature behind it works. */
const SECTIONS = [
  { path: "/today", label: "Today", icon: Sun },
  { path: "/dashboard", label: "Dashboard", icon: LayoutDashboard },
  { path: "/journeys", label: "Journeys", icon: Target },
  { path: "/focus", label: "Focus", icon: Timer },
  { path: "/journal", label: "Journal", icon: BookOpen },
  { path: "/timeline", label: "Timeline", icon: History },
  { path: "/ideas", label: "Ideas", icon: Lightbulb },
  { path: "/achievements", label: "Achievements", icon: Award },
  { path: "/preferences", label: "Preferences", icon: SlidersHorizontal },
  { path: "/account", label: "Account", icon: UserRound },
  { path: "/devices", label: "Devices", icon: MonitorSmartphone },
  { path: "/server", label: "Server", icon: Server },
];

export function AppShell({ user, config, offline, onUser, onSignedOut, onDisconnected }: Props) {
  return (
    <MemoryRouter>
      <div className="flex h-screen">
        <nav
          aria-label="Main"
          className="flex w-55 shrink-0 flex-col gap-1 border-border border-r bg-sunken p-3"
        >
          <p className="truncate px-2 pb-3 font-semibold">{user.display_name}</p>
          {SECTIONS.filter((s) => user.gamification || s.path !== "/achievements").map(
            ({ path, label, icon: Icon }) => (
              <NavLink
                key={path}
                to={path}
                className={({ isActive }) =>
                  cn(
                    "flex h-9 cursor-default items-center gap-2 rounded-control px-2 text-muted focus-visible:outline-2 focus-visible:outline-primary",
                    isActive ? "bg-surface font-semibold text-text" : "hover:text-text",
                  )
                }
              >
                <Icon className="size-4" />
                {label}
              </NavLink>
            ),
          )}
          <TimerSync />
          {offline && (
            <p role="status" className="mt-auto flex items-center gap-2 px-2 text-muted text-xs">
              <span className="size-2 rounded-full bg-danger" />
              Offline
            </p>
          )}
        </nav>

        <main className="min-w-0 flex-1 overflow-y-auto p-8">
          <div className="max-w-2xl">
            <Routes>
              <Route path="/" element={<Navigate to="/today" replace />} />
              <Route
                path="/today"
                element={
                  <>
                    {user.gamification && <Celebration />}
                    <TodayPage />
                  </>
                }
              />
              <Route path="/dashboard" element={<DashboardPage user={user} />} />
              <Route path="/journeys" element={<JourneysPage />} />
              <Route path="/focus" element={<FocusPage />} />
              <Route path="/journal" element={<JournalPage />} />
              <Route path="/timeline" element={<TimelinePage />} />
              <Route path="/ideas" element={<IdeasPage />} />
              <Route path="/achievements" element={<AchievementsPage />} />
              <Route path="/ideas/:id/start" element={<StartIdeaPage user={user} />} />
              <Route path="/journeys/new" element={<NewJourneyPage user={user} />} />
              <Route path="/journeys/:id" element={<JourneyPage user={user} />} />
              <Route path="/journeys/:id/edit" element={<EditJourneyPage user={user} />} />
              <Route
                path="/preferences"
                element={
                  <Page title="Preferences">
                    <PreferencesEditor user={user} submitLabel="Save" onSaved={onUser} />
                  </Page>
                }
              />
              <Route
                path="/account"
                element={
                  <Page title="Account">
                    <AccountPage user={user} onSaved={onUser} onSignedOut={onSignedOut} />
                  </Page>
                }
              />
              <Route
                path="/devices"
                element={
                  <Page title="Devices">
                    <DevicesPage onSignedOut={onSignedOut} />
                  </Page>
                }
              />
              <Route
                path="/server"
                element={
                  <Page title="Server">
                    <ServerStatus config={config} onDisconnected={onDisconnected} />
                  </Page>
                }
              />
            </Routes>
          </div>
        </main>
      </div>
    </MemoryRouter>
  );
}

function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <>
      <h1 className="mb-6 font-semibold text-xl">{title}</h1>
      {children}
    </>
  );
}
