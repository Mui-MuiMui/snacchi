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
export const IconClock = ({ size = 12 }: { size?: number }) => <Svg size={size}><circle cx="8" cy="8" r="6" /><path d="M8 4.5V8l2.5 1.5" /></Svg>;
export const IconCheck = () => <Svg size={14} width={1.8}><path d="M3 8.5l3.2 3L13 4.5" /></Svg>;
export const IconClose = () => <Svg size={14} width={1.6}><path d="M4 4l8 8M12 4l-8 8" /></Svg>;
export const IconWarn = ({ size = 28 }: { size?: number }) => <Svg size={size} width={1.2}><path d="M8 4.5v4M8 11.2v.3M8 1.5l6.5 12h-13z" /></Svg>;
export const IconBox = () => <Svg size={28} width={1.2}><path d="M2.5 4.5h11v8h-11zM2.5 7h11" /></Svg>;
export const IconPencil = () => <Svg size={14}><path d="M10.5 2.5l3 3-8 8h-3v-3zM9 4l3 3" /></Svg>;
export const IconGrip = () => <Svg size={14} fill="currentColor" width={0}><path d="M5 3h2v2H5zM9 3h2v2H9zM5 7h2v2H5zM9 7h2v2H9zM5 11h2v2H5zM9 11h2v2H9z" /></Svg>;
export const IconHome = () => <Svg><path d="M2.5 7.5L8 2.8l5.5 4.7M4 6.5v6.7h8V6.5M6.700 13.200V9.500h2.600v3.700" /></Svg>;
export const IconBell = () => <Svg><path d="M4 11V7a4 4 0 0 1 8 0v4l1.200 1H2.800zM6.700 13.800h2.600" /></Svg>;
export const IconHeart = () => <Svg><path d="M8 13.200L3 8.300a3 3 0 0 1 4.300-4.200l.7.7.7-.7A3 3 0 0 1 13 8.300z" /></Svg>;
export const IconZoom = () => <Svg><path d="M2.500 7a4.500 4.500 0 1 0 9 0a4.500 4.500 0 1 0-9 0M10.300 10.300l3.200 3.200M7 5.200v3.600M5.200 7h3.600" /></Svg>;
export const IconFlag = () => <Svg><path d="M4 14V2.500h8.500L10.500 5.700l2 3.300H4" /></Svg>;
export const IconSwap = () => <Svg><path d="M2 5.500h11M10.500 3L13 5.500 10.500 8M14 11H3M5.500 8.500L3 11l2.500 2.500" /></Svg>;
export const IconLayers = () => <Svg><path d="M8 2.500l6 3-6 3-6-3zM2 8.500l6 3 6-3M2 11.200l6 3 6-3" /></Svg>;
export const IconSave = () => <Svg><path d="M8 2.500v7.500M4.800 7L8 10.200 11.200 7M2.800 13.300h10.400" /></Svg>;
export const IconPerson = () => <Svg><path d="M5.300 5.500a2.700 2.700 0 1 0 5.400 0a2.700 2.700 0 1 0-5.400 0M2.800 13.500a5.200 4.500 0 0 1 10.400 0" /></Svg>;
export const IconImage = () => <Svg><path d="M3 2.500h10a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1M2.300 12.500L6 8.500l2.500 2.700l2-2l3.200 3.300M10.500 5.800h.1" /></Svg>;
export const IconGlobe = () => <Svg><path d="M2 8a6 6 0 1 0 12 0a6 6 0 1 0-12 0M2 8h12M8 2c-4 4-4 8 0 12c4-4 4-8 0-12" /></Svg>;
export const IconPower = () => <Svg><path d="M8 2.500v5M4.800 4.300a5 5 0 1 0 6.400 0" /></Svg>;
export const IconKeyboard = () => <Svg><path d="M2.500 4h11a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1M4 6.800h.1M6.700 6.800h.1M9.300 6.800h.1M12 6.800h.1M5 9.500h6" /></Svg>;
export const IconPhone = () => <Svg><path d="M5 1.800h6a1 1 0 0 1 1 1v10.400a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V2.800a1 1 0 0 1 1-1M7.200 12h1.600" /></Svg>;
