// Asked just before a tab goes to sleep (lifecycle.rs): would the page object to
// being closed? An upload, a half-written document... say so with "beforeunload".
// As when closing a tab in Chrome, only a page you used gets a say.
(() => {
  if (navigator.userActivation && !navigator.userActivation.hasBeenActive) return false;
  try {
    const e = document.createEvent("BeforeUnloadEvent");
    e.initEvent("beforeunload", false, true);
    dispatchEvent(e);
    return e.defaultPrevented || !!e.returnValue;
  } catch { return true; }
})()
