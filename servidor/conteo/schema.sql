-- La única tabla: cuántas PCs avisaron cada semana, por versión y edición. Nada más.
CREATE TABLE IF NOT EXISTS conteo (
  semana  TEXT    NOT NULL,
  version TEXT    NOT NULL,
  edicion TEXT    NOT NULL,
  n       INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (semana, version, edicion)
);
