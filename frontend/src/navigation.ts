import {
  Archive,
  Bell,
  CalendarDays,
  CircleUserRound,
  Folders,
  LayoutDashboard,
  ListChecks,
  Plug,
  Settings,
  SquareCheckBig,
} from "lucide-vue-next";
import type { ProjectSelection } from "./projects/organization";

export const navigation = {
  inbox: { label: "Inbox", icon: Bell },
  home: { label: "Dashboard", icon: LayoutDashboard },
  "my-work": { label: "My Work", icon: SquareCheckBig },
  everything: { label: "All tasks", icon: ListChecks },
  projects: { label: "Projects", icon: Folders },
  calendar: { label: "Calendar", icon: CalendarDays },
  crm: { label: "CRM", icon: CircleUserRound },
  archive: { label: "Archive", icon: Archive },
  integrations: { label: "Integrations", icon: Plug },
  settings: { label: "Settings", icon: Settings },
};
export type Destination = keyof typeof navigation;
export type WorkspacePage =
  "home" | "inbox" | "projects" | "crm" | "settings" | "integrations";

export function currentDestination(
  page: WorkspacePage,
  selection: ProjectSelection,
): Destination {
  if (page !== "projects" || typeof selection !== "string") return page;
  return selection;
}

export function initials(name: string) {
  const parts = name.trim().split(/\s+/);
  const first = Array.from(parts[0])[0] ?? "";
  const last = parts.length > 1 ? Array.from(parts[parts.length - 1])[0] : "";
  return (first + last).toUpperCase();
}
