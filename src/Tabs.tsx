import { Button } from "./ui/kit";

export interface TabDef {
  id: string;
  label: string;
}

interface Props {
  tabs: TabDef[];
  active: string;
  onSelect: (id: string) => void;
  className?: string;
}

export default function Tabs({ tabs, active, onSelect, className }: Props) {
  return (
    <div className={className ? `tabs ${className}` : "tabs"} role="tablist">
      {tabs.map((tab) => (
        <Button className="tab" key={tab.id} role="tab" data-active={active === tab.id || undefined} onClick={() => onSelect(tab.id)}>
          {tab.label}
        </Button>
      ))}
    </div>
  );
}
