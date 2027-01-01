// Sayfadaki indirme bağlantıları sürümden bağımsız kalsın diye paketler sabit adlarla yayınlanır.
export const ASSETS = {
  dmg: "Suzgec-mac.dmg",
  exe: "Suzgec-windows.exe",
  msi: "Suzgec-windows.msi",
  deb: "Suzgec-linux.deb",
  AppImage: "Suzgec-linux.AppImage",
};
/** Güncelleyicinin kullandığı arşiv ve imzalar. */
export const UPDATER = { "app.tar.gz": "Suzgec-mac.app.tar.gz" };

export function stableName(file) {
  // Tauri, AppImage araçlarını da (linuxdeploy-….AppImage) paketin yanına bırakır; yalnızca kendi paketlerimiz alınır.
  if (!/^Suzgec[._]/.test(file)) return null;
  const base = file.replace(/\.sig$/, "");
  const sig = file.endsWith(".sig") ? ".sig" : "";
  for (const [ext, name] of [...Object.entries(UPDATER), ...Object.entries(ASSETS)]) if (base.endsWith(`.${ext}`)) return name + sig;
  return null;
}
