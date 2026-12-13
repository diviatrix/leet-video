import { useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";

type TabId = "project" | "generation" | "export";
type GenId = "transcript" | "highlights" | "analysis";

interface Props {
  t: TFn;
  inspector: ReactNode;
  project: ReactNode;
  transcript: ReactNode;
  highlights: ReactNode;
  analysis: ReactNode;
  exporter: ReactNode;
  watermark: ReactNode;
}

const TABS: TabId[] = ["project", "generation", "export"];
const GEN_TABS: GenId[] = ["transcript", "highlights", "analysis"];

export default function SidebarTabs({
  t,
  inspector,
  project,
  transcript,
  highlights,
  analysis,
  exporter,
  watermark,
}: Props) {
  const [tab, setTab] = useState<TabId>("project");
  const [gen, setGen] = useState<GenId>("transcript");
  return (
    <div className="sidebar-tabs">
      <div className="sidebar-inspector">{inspector}</div>
      <Tabs
        className="sidebar-tabs-bar"
        tabs={TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
        active={tab}
        onSelect={(id) => setTab(id as TabId)}
      />
      <div className="sidebar-tabs-body">
        {tab === "project" && project}
        {tab === "generation" && (
          <div className="sidebar-gen">
            <Tabs
              className="sidebar-tabs-bar"
              tabs={GEN_TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
              active={gen}
              onSelect={(id) => setGen(id as GenId)}
            />
            <div className="sidebar-gen-body">
              {gen === "transcript" && transcript}
              {gen === "highlights" && highlights}
              {gen === "analysis" && analysis}
            </div>
          </div>
        )}
        {tab === "export" && (
          <div className="sidebar-export">
            {exporter}
            {watermark}
          </div>
        )}
      </div>
    </div>
  );
}
