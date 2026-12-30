import { createRoot } from "react-dom/client";

const root = document.getElementById("root");
if (root === null) throw new Error("No se encontró el elemento raíz");

createRoot(root).render(null);
