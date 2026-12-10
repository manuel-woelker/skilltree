import { render } from "solid-js/web";
import exampleMarkdown from "./example-skill-tree.md?raw";
import { SkillTreeView } from "./skill-tree-view.tsx";
import "./style.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("Missing Skilltree root element");
}

render(() => <SkillTreeView markdown={exampleMarkdown} />, root);
