#!/usr/bin/env bash
# Prueba de la cuenta regresiva del lanzador: carga shell/src/quickshell/launcher/Cuentas.js en node (sin su
# «.pragma library») con la fecha fija en el miércoles 23/12/2026. No crea ninguna cuenta de verdad.
#
#   pruebas/cuentas.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
command -v node >/dev/null || { echo "  --  sin node: no se prueba la cuenta regresiva"; exit 0; }

{
  tail -n +2 "$AQUI/shell/src/quickshell/launcher/Cuentas.js"
  cat <<'JS'
let fallos = 0;
function probar(nombre, ok) { console.log((ok ? "  ok  " : "  MAL ") + nombre); if (!ok) fallos++; }
const AHORA = new Date(2026, 11, 23, 14, 0, 0).getTime();   // miércoles
function caso(frase, fecha, nombre, extra, ahora) {
  const r = interpretar(frase, ahora || AHORA, extra);
  const ok = r !== null && r.fecha === fecha && r.nombre === nombre;
  probar("«" + frase + "» → " + nombre + " " + fecha + (ok ? "" : "   salió " + JSON.stringify(r)), ok);
}
function no(frase, extra) {
  const r = interpretar(frase, AHORA, extra);
  probar("«" + frase + "» no es cuenta" + (r === null ? "" : "   salió " + JSON.stringify(r)), r === null);
}

console.log("== español");
caso("examen el 15", "2027-01-15", "Examen");                 // el 15 de diciembre ya pasó
caso("examen el 25", "2026-12-25", "Examen");
caso("examen el 23", "2026-12-23", "Examen");                 // hoy
caso("examen el 15 de enero", "2027-01-15", "Examen");
caso("Examen de mates el 3 de marzo de 2027", "2027-03-03", "Examen de mates");
caso("navidad 25 diciembre", "2026-12-25", "Navidad");
caso("viaje el viernes", "2026-12-25", "Viaje");
caso("viaje el miércoles", "2026-12-30", "Viaje");            // hoy es miércoles: el que sigue
caso("viaje este miércoles", "2026-12-23", "Viaje");
caso("entrega el próximo lunes", "2026-12-28", "Entrega");
caso("cumple mañana", "2026-12-24", "Cumple");
caso("cumple pasado mañana", "2026-12-25", "Cumple");
caso("entrega 15/01", "2027-01-15", "Entrega");
caso("entrega 15/1/2027", "2027-01-15", "Entrega");
caso("el examen es el 15", "2027-01-15", "Examen");
caso("el 15 de enero examen", "2027-01-15", "Examen");
caso("pago el 31", "2026-12-31", "Pago");
caso("pago el 31", "2027-03-31", "Pago", null, new Date(2027, 1, 1).getTime());   // febrero no tiene 31
caso("cumple 29 de febrero", "2028-02-29", "Cumple");

console.log("== inglés");
caso("exam on the 15th", "2027-01-15", "Exam");
caso("exam on 15", "2027-01-15", "Exam");
caso("trip on friday", "2026-12-25", "Trip");
caso("trip next wednesday", "2026-12-30", "Trip");
caso("birthday tomorrow", "2026-12-24", "Birthday");
caso("exam january 15", "2027-01-15", "Exam");
caso("exam on jan 15th", "2027-01-15", "Exam");
caso("exam 15 january", "2027-01-15", "Exam");
caso("rent 1/15", "2027-01-15", "Rent", { mesPrimero: true });
caso("rent 1/15", "2027-01-15", "Rent");                      // 15 no puede ser mes

console.log("== otros idiomas (palabras de las traducciones, meses de Qt)");
const fr = { el: ["le", "pour le"], manana: ["demain"], meses: [["janvier"]], dias: [[], [], [], [], [], ["vendredi"]] };
caso("examen le 15 janvier", "2027-01-15", "Examen", fr);
caso("voyage le vendredi", "2026-12-25", "Voyage", fr);
caso("fête demain", "2026-12-24", "Fête", fr);
caso("Prüfung am 15. Januar", "2027-01-15", "Prüfung", { el: ["am"], meses: [["Januar"]] });
caso("Prüfung am 15.01.", "2027-01-15", "Prüfung", { el: ["am"] });
caso("экзамен 15 января", "2027-01-15", "Экзамен", { meses: [["января", "январь"]] });
caso("考试15号", "2027-01-15", "考试");
caso("1月15日テスト", "2027-01-15", "テスト");
caso("시험 1월 15일", "2027-01-15", "시험");
caso("明天考试", "2026-12-24", "考试");

console.log("== lo que no es cuenta regresiva");
["examen", "el 15", "mañana", "black friday", "python 3.12", "15/01", "2+2", "100/4 + 15/01", "5 km a millas",
 "fotos 2026", "ventana 15", "noticias de hoy", "entrenar 5 de la mañana", "el clima de mañana",
 "mañana de lluvia", "> sleep 15", "? vuelos el viernes", "windows 11", "gta 5"].forEach(f => no(f));

console.log("== días y lista");
probar("de hoy al 15 de enero van 23", dias("2027-01-15", "2026-12-23") === 23);
probar("el cambio de horario no cambia la cuenta", dias("2027-04-06", "2027-04-05") === 1);
const v = vigentes([{ nombre: "b", fecha: "2027-01-02" }, { nombre: "vieja", fecha: "2026-12-22" },
  { nombre: "hoy", fecha: "2026-12-23" }, { nombre: 3, fecha: "2027-01-01" }, null], "2026-12-23");
probar("las pasadas se van y quedan en orden", v.map(c => c.nombre).join() === "hoy,b");
probar("un archivo raro da lista vacía", vigentes({ x: 1 }, "2026-12-23").length === 0);
probar("«cuenta regresiva» pide la lista", esLista("Cuenta regresiva") && esLista("countdowns"));
probar("«cuentas» no la pide", !esLista("cuentas"));
process.exit(fallos ? 1 : 0);
JS
} | node - && { echo "Todo bien"; exit 0; }
echo "Fallaron pruebas de la cuenta regresiva."
exit 1
