import { render } from "solid-js/web";
import overviewMarkdown from "../../skill-trees/drawing/drawing.skill-tree.md?raw";
import { SkillTreeView } from "./skill-tree-view.tsx";
import "./style.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("Missing Skilltree root element");
}

const overview = { path: "skill-trees/drawing/drawing.skill-tree.md", markdown: overviewMarkdown };
const files = import.meta.glob<string>("../../skill-trees/drawing/*.skill.md", {
  query: "?raw",
  import: "default",
  eager: true,
});
const skills = Object.entries(files).map(([path, markdown]) => ({ path: path.slice("../../".length), markdown }));

render(() => <SkillTreeView overview={overview} skills={skills} />, root);
