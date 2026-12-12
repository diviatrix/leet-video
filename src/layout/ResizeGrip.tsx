import { startGripDrag } from "./grip";

interface Props {
  orientation: "timeline" | "sidebar";
  title: string;
  onDelta: (delta: number) => void;
}

export default function ResizeGrip({ orientation, title, onDelta }: Props) {
  const sidebar = orientation === "sidebar";
  return (
    <div
      className={sidebar ? "sidebar-grip" : "timeline-grip"}
      title={title}
      onPointerDown={(e) => startGripDrag(e, sidebar ? "x" : "y", onDelta)}
    >
      <span className={sidebar ? "grip-bar-v" : "grip-bar"} />
    </div>
  );
}
