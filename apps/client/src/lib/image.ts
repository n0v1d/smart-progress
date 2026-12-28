/** The server's limit for a cover image, after decoding. */
const MAX_BYTES = 700 * 1024;
const MAX_SIDE = 1280;

/**
 * Redraws a picture as a small JPEG and returns it as base64. This keeps uploads
 * small and drops hidden details such as where a photo was taken.
 */
export async function shrinkImage(file: Blob): Promise<string> {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, MAX_SIDE / bitmap.width, MAX_SIDE / bitmap.height);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * scale));
  canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("This computer could not process the image.");
  // JPEG has no transparency.
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();

  for (const quality of [0.85, 0.7, 0.5]) {
    const data = canvas.toDataURL("image/jpeg", quality).split(",")[1] ?? "";
    if (data && data.length * 0.75 <= MAX_BYTES) return data;
  }
  throw new Error("That image is too detailed. Try a smaller one.");
}
