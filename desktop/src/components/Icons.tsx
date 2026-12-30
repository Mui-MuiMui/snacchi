import type { ReactNode } from "react";

function Svg({ children, size = 16, fill = "none", width = 1.5 }: { children: ReactNode; size?: number; fill?: string; width?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill={fill} stroke="currentColor" strokeWidth={width} aria-hidden="true">
      {children}
    </svg>
  );
}

export const IconPlus = () => <Svg><path d="M8 3v10M3 8h10" /></Svg>;
export const IconSearch = () => <Svg><path d="M2.500 7a4.500 4.500 0 1 0 9 0a4.500 4.500 0 1 0-9 0M10.300 10.300l3.200 3.200" /></Svg>;
export const IconPaste = () => <Svg><path d="M5.5 3H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V4a1 1 0 0 0-1-1h-1.5M6 1.8h4v2.400H6zM5.800 9.200h4.400M8.300 7.200l2 2-2 2" /></Svg>;
export const IconCopy = () => <Svg><path d="M6 5.5h6.500v8H6zM3.500 10.500v-8H10" /></Svg>;
export const IconBookmark = () => <Svg><path d="M4 2.500h8v11L8 10.500l-4 3z" /></Svg>;
export const IconSettings = () => (
  <Svg><path d="M2 5h12M2 11h12" /><circle cx="6" cy="5" r="1.8" fill="var(--color-bg)" /><circle cx="10" cy="11" r="1.8" fill="var(--color-bg)" /></Svg>
);
export const IconBack = () => <Svg size={14} width={1.6}><path d="M10 3L5 8l5 5" /></Svg>;
export const IconForward = () => <Svg size={14} width={1.6}><path d="M6 3l5 5-5 5" /></Svg>;
export const IconUp = () => <Svg size={14} width={1.6}><path d="M3 10l5-5 5 5" /></Svg>;
export const IconDown = () => <Svg size={14} width={1.6}><path d="M3 6l5 5 5-5" /></Svg>;
export const IconReload = () => <Svg size={14} width={1.6}><path d="M13 8a5 5 0 1 1-1.6-3.7M13 2.5v3h-3" /></Svg>;
export const IconMore = () => <Svg fill="currentColor" width={0}><circle cx="3.5" cy="8" r="1.2" /><circle cx="8" cy="8" r="1.2" /><circle cx="12.5" cy="8" r="1.2" /></Svg>;
export const IconClock = () => <Svg size={12}><circle cx="8" cy="8" r="6" /><path d="M8 4.5V8l2.5 1.5" /></Svg>;
export const IconCheck = () => <Svg size={14} width={1.8}><path d="M3 8.5l3.2 3L13 4.5" /></Svg>;
export const IconClose = () => <Svg size={14} width={1.6}><path d="M4 4l8 8M12 4l-8 8" /></Svg>;
export const IconWarn = ({ size = 28 }: { size?: number }) => <Svg size={size} width={1.2}><path d="M8 4.5v4M8 11.2v.3M8 1.5l6.5 12h-13z" /></Svg>;
export const IconBox = () => <Svg size={28} width={1.2}><path d="M2.5 4.5h11v8h-11zM2.5 7h11" /></Svg>;
export const IconPencil = () => <Svg size={14}><path d="M10.5 2.5l3 3-8 8h-3v-3zM9 4l3 3" /></Svg>;
export const IconGrip = () => <Svg size={14} fill="currentColor" width={0}><path d="M5 3h2v2H5zM9 3h2v2H9zM5 7h2v2H5zM9 7h2v2H9zM5 11h2v2H5zM9 11h2v2H9z" /></Svg>;
