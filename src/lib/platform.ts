// Which kind of device QSOXchange is on: a phone or tablet gets the field view (see FieldView) in place of the
// desktop's title bar and panels. A computer can try it with ?field in the address, or by setting
// localStorage "qsoxchange.field" to "1".

const agent = typeof navigator !== "undefined" ? navigator.userAgent : "";

/** Android, or an iPhone or iPad. */
export const isMobile = /Android|iPhone|iPad/.test(agent);

function asked(): boolean {
  try {
    return new URLSearchParams(location.search).has("field") || localStorage.getItem("qsoxchange.field") === "1";
  } catch {
    return false;
  }
}

/** Whether the field view is shown. */
export const fieldView = isMobile || asked();
