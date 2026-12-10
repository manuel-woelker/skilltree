import { render } from "solid-js/web";

const root = document.getElementById("root");
if (!root) {
  throw new Error("Missing Skilltree root element");
}

render(
  () => (
    <main>
      <h1>Skilltree</h1>
    </main>
  ),
  root,
);
