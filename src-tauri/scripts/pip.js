// Floating video: the biggest playing video on the page goes into a
// picture-in-picture window above everything. Again to bring it back.
(async () => {
  if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return "closed"; }
  const videos = [...document.querySelectorAll("video")].filter((v) => v.readyState > 0);
  if (!videos.length) return "none";
  videos.sort((a, b) => (b.paused - a.paused) * -1 || b.clientWidth * b.clientHeight - a.clientWidth * a.clientHeight);
  const v = videos.find((x) => !x.paused) || videos[0];
  v.disablePictureInPicture = false;
  await v.requestPictureInPicture();
  return "open";
})()
