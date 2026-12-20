import {
  BookOpen,
  Box,
  Briefcase,
  CodeXml,
  Coffee,
  Component,
  Globe,
  GraduationCap,
  Heart,
  Hexagon,
  House,
  Layers,
  Music,
  Orbit,
  Palette,
  Rocket,
  Shapes,
  Target,
} from "lucide-vue-next";

export const spaceIcons = {
  box: Box,
  layers: Layers,
  orbit: Orbit,
  hexagon: Hexagon,
  component: Component,
  shapes: Shapes,
  briefcase: Briefcase,
  house: House,
  code: CodeXml,
  palette: Palette,
  rocket: Rocket,
  globe: Globe,
  book: BookOpen,
  graduation: GraduationCap,
  heart: Heart,
  music: Music,
  coffee: Coffee,
  target: Target,
};

// Keep the original rotation independent of the selectable presets.
const automaticIcons = [
  "box",
  "layers",
  "orbit",
  "hexagon",
  "component",
  "shapes",
] as const;
const automaticColors = [
  "green",
  "blue",
  "purple",
  "orange",
  "indigo",
  "pink",
] as const;

export const spaceColors = [
  ...automaticColors,
  "red",
  "cyan",
  "lime",
  "slate",
] as const;

export interface SpaceAppearance {
  icon: keyof typeof spaceIcons | null;
  color: (typeof spaceColors)[number] | null;
}

export function resolveAppearance(id: number, appearance?: SpaceAppearance) {
  return {
    icon: appearance?.icon ?? automaticIcons[(id - 1) % automaticIcons.length],
    color:
      appearance?.color ?? automaticColors[(id - 1) % automaticColors.length],
  };
}
