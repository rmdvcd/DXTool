"use strict";

const byId = (id) => document.getElementById(id);
let toastTimer;

function showToast(message, isError = false) {
  const toast = byId("toast");
  toast.textContent = message;
  toast.classList.toggle("error", isError);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { toast.textContent = ""; }, 6000);
}

async function request(url) {
  const response = await fetch(url, { headers: { Accept: "application/json" } });
  const text = await response.text();
  let data = null;
  try { data = JSON.parse(text); } catch (_) { /* The status error below is more useful. */ }
  if (!response.ok) {
    throw new Error(data && data.error ? data.error : `HTTP ${response.status}`);
  }
  if (data === null) throw new Error("La API devolvió una respuesta no válida.");
  return data;
}

function setFields(id, section) {
  const container = byId(id);
  container.replaceChildren();
  const fields = section && Array.isArray(section.fields) ? section.fields : [];
  if (fields.length === 0) {
    const term = document.createElement("dt");
    term.textContent = "Estado";
    const description = document.createElement("dd");
    description.textContent = "No hay datos disponibles.";
    container.append(term, description);
    return;
  }
  for (const field of fields) {
    const term = document.createElement("dt");
    term.textContent = field.key;
    const description = document.createElement("dd");
    description.textContent = field.value;
    container.append(term, description);
  }
}

function sectionMap(report) {
  return new Map((report.sections || []).map((section) => [section.name, section]));
}

function formatBytes(value) {
  let size = Number(value) || 0;
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size.toFixed(unit === 0 ? 0 : 2)} ${units[unit]}`;
}

function renderChecks(checks) {
  const list = byId("check-list");
  list.replaceChildren();
  const counts = { pass: 0, warn: 0, fail: 0, skip: 0 };
  if (!checks || checks.length === 0) {
    const item = document.createElement("li");
    item.textContent = "No hay comprobaciones disponibles.";
    list.append(item);
    byId("check-summary").textContent = "Sin checks";
    return;
  }
  for (const check of checks) {
    counts[check.status] = (counts[check.status] || 0) + 1;
    const item = document.createElement("li");
    const badge = document.createElement("span");
    badge.className = `badge ${check.status}`;
    badge.textContent = check.status;
    const id = document.createElement("span");
    id.className = "check-id";
    id.textContent = check.id;
    const message = document.createElement("span");
    message.textContent = check.message;
    item.append(badge, id, message);
    list.append(item);
  }
  byId("check-summary").textContent =
    `${counts.pass} pass · ${counts.warn} warn · ${counts.fail} fail · ${counts.skip} skip`;
}

function renderProcesses(section) {
  const rows = byId("process-rows");
  rows.replaceChildren();
  const fields = section && Array.isArray(section.fields) ? section.fields : [];
  const values = new Map(fields.map((field) => [field.key, field.value]));
  const processes = fields
    .filter((field) => field.key.startsWith("process.") && field.key.endsWith(".pid"))
    .map((field) => {
      const prefix = field.key.slice(0, -".pid".length);
      return { pid: field.value, name: values.get(`${prefix}.name`) || "unknown" };
    });
  const total = values.get("process_count") || "0";
  byId("process-summary").textContent = `${total} procesos · ${processes.length} visibles`;
  if (processes.length === 0) {
    const row = document.createElement("tr");
    const cell = document.createElement("td");
    cell.colSpan = 2;
    cell.textContent = "No hay procesos para mostrar.";
    row.append(cell);
    rows.append(row);
    return;
  }
  for (const process of processes) {
    const row = document.createElement("tr");
    const pid = document.createElement("td");
    pid.textContent = process.pid;
    const name = document.createElement("td");
    name.textContent = process.name;
    row.append(pid, name);
    rows.append(row);
  }
}

function renderReport(report) {
  const sections = sectionMap(report);
  setFields("system-fields", sections.get("system"));
  setFields("hardware-fields", sections.get("hardware"));
  setFields("disk-fields", sections.get("storage"));
  renderChecks(report.checks || []);
  renderProcesses(sections.get("processes"));
  const errors = report.errors || [];
  byId("errors-card").hidden = errors.length === 0;
  const errorList = byId("error-list");
  errorList.replaceChildren();
  for (const error of errors) {
    const item = document.createElement("li");
    item.textContent = error;
    errorList.append(item);
  }
  const status = byId("connection-status");
  status.className = "badge pass";
  status.textContent = "Actualizado";
}

async function loadReport() {
  try {
    const report = await request("/api/report?checks=all");
    renderReport(report);
  } catch (error) {
    const status = byId("connection-status");
    status.className = "badge fail";
    status.textContent = "Error";
    showToast(`No se pudo cargar el diagnóstico: ${error.message}`, true);
  }
}

function makeModuleCard(module) {
  const card = document.createElement("article");
  card.className = "module";
  const title = document.createElement("h3");
  title.textContent = module.name;
  const description = document.createElement("p");
  description.textContent = module.description;
  const references = document.createElement("p");
  references.className = "module-references";
  references.textContent = `Referencias: ${(module.references || []).join(" · ")}`;
  const footer = document.createElement("div");
  footer.className = "module-footer";
  const code = document.createElement("span");
  code.className = "module-code";
  code.textContent = module.id;
  const risk = document.createElement("span");
  risk.className = `badge ${module.risk}`;
  risk.textContent = `${module.risk} · ${module.status}`;
  footer.append(code, risk);
  const planButton = document.createElement("button");
  planButton.type = "button";
  planButton.className = "secondary";
  planButton.textContent = "Generar plan";
  planButton.addEventListener("click", () => {
    byId("job-module").value = module.id;
    showView("jobs");
    byId("job-target").focus();
  });
  card.append(title, description, references, footer, planButton);
  return card;
}

async function loadModules() {
  try {
    const data = await request("/api/modules");
    const grid = byId("module-grid");
    const select = byId("job-module");
    grid.replaceChildren();
    select.replaceChildren();
    for (const module of data.modules || []) {
      grid.append(makeModuleCard(module));
      const option = document.createElement("option");
      option.value = module.id;
      option.textContent = `${module.name} (${module.risk})`;
      select.append(option);
    }
  } catch (error) {
    showToast(`No se pudieron cargar los módulos: ${error.message}`, true);
  }
}

function renderUsageNode(node, parent) {
  const item = document.createElement("li");
  const line = document.createElement("div");
  line.className = "node-line";
  const name = document.createElement("span");
  name.textContent = node.name;
  const size = document.createElement("span");
  size.className = "node-size";
  size.textContent = `${formatBytes(node.size_bytes)} · ${node.file_count} archivos`;
  line.append(name, size);
  const path = document.createElement("div");
  path.className = "node-path";
  path.textContent = node.path;
  item.append(line, path);
  if (node.children && node.children.length > 0) {
    const children = document.createElement("ul");
    for (const child of node.children) renderUsageNode(child, children);
    item.append(children);
  }
  parent.append(item);
}

function renderUsage(report) {
  const root = report.root;
  byId("storage-summary").textContent =
    `${root.path} · ${formatBytes(root.size_bytes)} · ${root.file_count} archivos` +
    (report.truncated ? " · resultado truncado por el límite" : "");
  const tree = byId("usage-tree");
  tree.replaceChildren();
  renderUsageNode(root, tree);
  if (report.errors && report.errors.length > 0) {
    const item = document.createElement("li");
    item.textContent = `Advertencias: ${report.errors.join(" | ")}`;
    tree.append(item);
  }
}

async function analyzeStorage(event) {
  event.preventDefault();
  const button = event.currentTarget.querySelector("button[type=submit]");
  button.disabled = true;
  byId("storage-summary").textContent = "Analizando…";
  const params = new URLSearchParams({
    path: byId("storage-path").value,
    max_entries: byId("storage-limit").value,
  });
  try {
    const report = await request(`/api/storage/usage?${params.toString()}`);
    renderUsage(report);
  } catch (error) {
    byId("storage-summary").textContent = "";
    showToast(`Error de análisis: ${error.message}`, true);
  } finally {
    button.disabled = false;
  }
}

async function planJob(event) {
  event.preventDefault();
  const params = new URLSearchParams({
    module: byId("job-module").value,
    operation: byId("job-operation").value,
    target: byId("job-target").value,
  });
  try {
    const plan = await request(`/api/jobs/plan?${params.toString()}`);
    byId("job-output").textContent = JSON.stringify(plan, null, 2);
  } catch (error) {
    byId("job-output").textContent = `Error: ${error.message}`;
  }
}

function showView(name) {
  document.querySelectorAll(".tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.view === name);
  });
  document.querySelectorAll(".view").forEach((view) => {
    view.hidden = view.id !== `view-${name}`;
  });
}

function bindEvents() {
  document.querySelectorAll(".tab").forEach((tab) => {
    tab.addEventListener("click", () => showView(tab.dataset.view));
  });
  byId("refresh-button").addEventListener("click", () => {
    loadReport();
    loadModules();
  });
  byId("storage-form").addEventListener("submit", analyzeStorage);
  byId("job-form").addEventListener("submit", planJob);
}

document.addEventListener("DOMContentLoaded", () => {
  bindEvents();
  loadReport();
  loadModules();
});
