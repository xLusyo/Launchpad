import type { Kind } from "../projects/organization";
import type { Priority } from "../projects/tasks/tasks";

export interface Company {
  id: number;
  name: string;
  website: string | null;
  archivedAt: string | null;
}

export interface Contact {
  id: number;
  companyId: number | null;
  name: string;
  email: string | null;
  phone: string | null;
  archivedAt: string | null;
}

export interface LinkedTask {
  contactId: number;
  taskId: number;
  listId: number;
  title: string;
}

export interface LinkedProject {
  companyId: number;
  itemId: number;
  name: string;
  kind: Kind;
}

export interface CrmData {
  companies: Company[];
  contacts: Contact[];
  linkedTasks: LinkedTask[];
  linkedProjects: LinkedProject[];
}

export type CrmChange =
  | {
      action: "save_company";
      id: number | null;
      name: string;
      website: string | null;
    }
  | {
      action: "save_contact";
      id: number | null;
      name: string;
      email: string | null;
      phone: string | null;
      companyId: number | null;
    }
  | {
      action: "set_company_archived" | "set_contact_archived";
      id: number;
      archived: boolean;
    };

export interface Choice {
  id: number;
  name: string;
  archived: boolean;
}

export interface CompanyLink {
  linked: Choice | null;
  available: Choice[];
}

export interface ContactLinks {
  linked: Choice[];
  available: Choice[];
}

export interface Attachment {
  id: number;
  name: string;
  bytes: number;
  createdAt: string;
}

export interface Reminder {
  daysBefore: number;
  localMinute: number;
}

export interface InboxItem {
  id: number;
  taskId: number | null;
  listId: number | null;
  kind: "reminder" | "automation";
  title: string;
  message: string;
  createdAt: string;
  readAt: string | null;
  desktopState: "inbox" | "pending" | "attempted" | "sent" | "failed";
}

export interface Inbox {
  items: InboxItem[];
  unread: number;
  desktopEnabled: boolean;
}

export type RuleTrigger = "created" | "status_entered";
export type RuleAction = "priority" | "tag" | "inbox";
export interface Rule {
  id: number;
  name: string;
  enabled: boolean;
  trigger: RuleTrigger;
  statusId: number | null;
  action: RuleAction;
  actionValue: Priority | string;
}

export type CrmRequest =
  | { kind: "company"; company?: Company }
  | { kind: "contact"; contact?: Contact };
