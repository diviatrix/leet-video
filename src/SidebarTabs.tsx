import { useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";

type TabId = "dynamics" | "transcript" | "export";

interface Props {
  t: TFn;
  dynamics: ReactNode;
  transcript: ReactNode;
  exporter: ReactNode;
}

const TABS: TabId[] = ["dynamics", "transcript", "export"];

export default function SidebarTabs({ t, dynamics, transcript, exporter }: Props) {
  const [tab, setTab] = useState<TabId>("dynamics");

  return (
    <div className="sidebar-tabs">
      <Tabs
        className="sidebar-tabs-bar"
        tabs={TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
        active={tab}
        onSelect={(id) => setTab(id as TabId)}
      />
      <div className="sidebar-tabs-body">
        {tab === "dynamics" && dynamics}
        {tab === "transcript" && transcript}
        {tab === "export" && exporter}
      </div>
    </div>
  );
}
