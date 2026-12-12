import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { blockBrowserContextMenu } from "./lib/contextMenu";
import "./index.css";

document.addEventListener("contextmenu", blockBrowserContextMenu);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
