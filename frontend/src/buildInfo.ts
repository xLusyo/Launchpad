import { inject, type InjectionKey } from "vue";

export interface BuildInfo {
  releaseVersion: string | null;
  googleCalendar: boolean;
}

export const buildInfo: InjectionKey<BuildInfo> = Symbol("buildInfo");

export function useBuildInfo() {
  const info = inject(buildInfo);
  if (!info) throw new Error("Missing Launchpad build information.");
  return info;
}
