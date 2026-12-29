// A Short's own page: the same video on YouTube's normal page.
const open = () => {
  const id = /^\/shorts\/([\w-]{5,20})/.exec(location.pathname);
  if (id) location.replace(`/watch?v=${id[1]}`);
};
open();
// YouTube changes pages without loading them.
document.addEventListener("yt-navigate-start", () => setTimeout(open, 0));
document.addEventListener("yt-navigate-finish", open);
