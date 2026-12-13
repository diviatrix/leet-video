import { useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";

type TabId =
  | "markers"
  | "dynamics"
  | "tracks"
  | "library"
  | "transcript"
  | "highlights"
  | "export"
  | "overlays"
  | "watermark";

interface Props {
  t: TFn;
  markers: ReactNode;
  dynamics: ReactNode;
  tracks: ReactNode;
  library: ReactNode;
  transcript: ReactNode;
  highlights: ReactNode;
  exporter: ReactNode;
  overlays: ReactNode;
  watermark: ReactNode;
}

const TABS: TabId[] = [
  "markers",
  "dynamics",
  "tracks",
  "library",
  "transcript",
  "highlights",
  "export",
  "overlays",
  "watermark",
];

export default function SidebarTabs({
  t,
  markers,
  dynamics,
  tracks,
  library,
  transcript,
  highlights,
  exporter,
  overlays,
  watermark,
}: Props) {
  const [tab, setTab] = useState<TabId>("markers");

  return (
    <div className="sidebar-tabs">
      <Tabs
        className="sidebar-tabs-bar"
        tabs={TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
        active={tab}
        onSelect={(id) => setTab(id as TabId)}
      />
      <div className="sidebar-tabs-body">
        {tab === "markers" && markers}
        {tab === "dynamics" && dynamics}
        {tab === "tracks" && tracks}
        {tab === "library" && library}
        {tab === "transcript" && transcript}
        {tab === "highlights" && highlights}
        {tab === "export" && exporter}
        {tab === "overlays" && overlays}
        {tab === "watermark" && watermark}
      </div>
    </div>
  );
}
