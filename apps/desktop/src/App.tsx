import { useEffect, useMemo, useState } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Blocks, Download, Gamepad2, HardDrive, Home, Settings, ShieldCheck, UserRound, ChevronDown, Play, Plus, Trash2, Monitor, Menu, X, LogIn, UserPlus, Film, FolderOpen, AlertCircle, CheckCircle2 } from "lucide-react";

type Page = "home" | "installations" | "accounts" | "settings";
type Profile = { id: string; name: string; kind: "offline" | "microsoft"; createdAt: number };
type Preferences = { ram: number; backgroundEnabled: boolean; reduceMotion: boolean };
type VersionSummary = { id: string; kind: string; url: string; release_time?: string };
type DeviceLogin = { user_code: string; verification_uri: string; expires_in: number; interval: number; message: string; device_code: string };
type InstallResult = { version_id: string; game_dir: string; client_jar: string; libraries_downloaded: number; assets_downloaded: number; java_major?: number };
type JavaInfo = { executable: string; major?: number };
const nav = [
  { id: "home" as const, label: "Accueil", icon: Home },
  { id: "installations" as const, label: "Installations", icon: Blocks },
  { id: "accounts" as const, label: "Comptes", icon: UserRound },
  { id: "settings" as const, label: "Paramètres", icon: Settings },
];
const read = <T,>(key: string, fallback: T): T => {
  try { const raw = localStorage.getItem(key); return raw ? JSON.parse(raw) as T : fallback; }
  catch { return fallback; }
};
export default function App() {
  const [page, setPage] = useState<Page>("home");
  const [mobileNav, setMobileNav] = useState(false);
  const [profiles, setProfiles] = useState<Profile[]>(() => read("movus.profiles", []));
  const [activeId, setActiveId] = useState<string | null>(() => read<string | null>("movus.activeProfile", null));
  const [prefs, setPrefs] = useState<Preferences>(() => read("movus.preferences", { ram: 4, backgroundEnabled: true, reduceMotion: false }));
  const [profileName, setProfileName] = useState("");
  const [profileError, setProfileError] = useState("");
  const [videoAvailable, setVideoAvailable] = useState(true);
  const [showAccountForm, setShowAccountForm] = useState(false);
  const [officialInfo, setOfficialInfo] = useState(false);
  const [versions, setVersions] = useState<VersionSummary[]>([]);
  const [selectedVersion, setSelectedVersion] = useState<string>(() => read("movus.selectedVersion", ""));
  const [versionsLoading, setVersionsLoading] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [installMessage, setInstallMessage] = useState("");
  const [javaInfo, setJavaInfo] = useState<JavaInfo | null>(null);
  const [requiredJavaMajor, setRequiredJavaMajor] = useState(21);
  const [installingJava, setInstallingJava] = useState(false);
  const [loaderKind, setLoaderKind] = useState("fabric");
  const [loaderVersion, setLoaderVersion] = useState("latest");
  const [installingMod, setInstallingMod] = useState(false);
  const [modMessage, setModMessage] = useState("");
  const [deviceLogin, setDeviceLogin] = useState<DeviceLogin | null>(null);
  const [authBusy, setAuthBusy] = useState(false);
  const [authMessage, setAuthMessage] = useState("");
  const [installedVersions, setInstalledVersions] = useState<string[]>(() => read("movus.installedVersions", []));
  const [launching, setLaunching] = useState(false);
  const [launchMessage, setLaunchMessage] = useState("");

  useEffect(() => { localStorage.setItem("movus.profiles", JSON.stringify(profiles)); }, [profiles]);
  useEffect(() => { localStorage.setItem("movus.activeProfile", JSON.stringify(activeId)); }, [activeId]);
  useEffect(() => { localStorage.setItem("movus.preferences", JSON.stringify(prefs)); }, [prefs]);
  useEffect(() => { localStorage.setItem("movus.installedVersions", JSON.stringify(installedVersions)); }, [installedVersions]);
  useEffect(() => { localStorage.setItem("movus.selectedVersion", JSON.stringify(selectedVersion)); }, [selectedVersion]);
  useEffect(() => {
    invoke<VersionSummary[]>("list_minecraft_versions").then(items => {
      setVersions(items);
      const latest = items.find(v => v.kind === "release");
      if (latest && !selectedVersion) setSelectedVersion(latest.id);
    }).catch(e => setInstallMessage(String(e)));
    invoke<JavaInfo | null>("detect_java_runtime").then(setJavaInfo).catch(() => setJavaInfo(null));
  }, []);
  async function refreshVersions() {
    setVersionsLoading(true);
    try {
      const items = await invoke<VersionSummary[]>("list_minecraft_versions");
      setVersions(items);
      const latest = items.find(v => v.kind === "release");
      if (latest && !selectedVersion) setSelectedVersion(latest.id);
    } catch (e) { setInstallMessage(String(e)); }
    finally { setVersionsLoading(false); }
  }
  async function installSelectedVersion() {
    if (!selectedVersion) return;
    setInstalling(true);
    setInstallMessage("Téléchargement des fichiers officiels Mojang…");
    try {
      const result = await invoke<InstallResult>("install_minecraft_version", { versionId: selectedVersion });
      setInstallMessage("Installation " + result.version_id + " terminée : client, " + result.libraries_downloaded + " bibliothèques et " + result.assets_downloaded + " assets vérifiés.");
      if (result.java_major) setRequiredJavaMajor(result.java_major);
      setInstalledVersions(old => old.includes(result.version_id) ? old : [...old, result.version_id]);
    } catch (e) { setInstallMessage("Échec : " + String(e)); }
    finally { setInstalling(false); }
  }
  async function repairSelectedVersion() {
    if (!selectedVersion || !versions.some(v => v.id === selectedVersion)) return;
    setInstalling(true); setInstallMessage("Vérification et réparation des fichiers…");
    try {
      const result = await invoke<InstallResult>("repair_minecraft_version", { versionId: selectedVersion });
      setInstallMessage("Réparation " + result.version_id + " terminée. Les fichiers manquants ou altérés ont été retéléchargés.");
      setInstalledVersions(old => old.includes(result.version_id) ? old : [...old, result.version_id]);
    } catch (e) { setInstallMessage("Réparation impossible : " + String(e)); }
    finally { setInstalling(false); }
  }
  async function installLoader() {
    if (!selectedVersion || !versions.some(v => v.id === selectedVersion)) { setModMessage("Choisis d'abord une version vanilla Minecraft dans le catalogue."); return; }
    if (loaderKind !== "fabric" && (!loaderVersion.trim() || loaderVersion.trim() === "latest")) { setModMessage("Saisis la version exacte du loader Forge ou NeoForge."); return; }
    setInstallingMod(true); setModMessage("Installation du loader officiel…");
    try {
      const command = loaderKind === "fabric" ? "install_fabric_loader" : loaderKind === "forge" ? "install_forge_loader" : "install_neoforge_loader";
      const result = await invoke<{loader:string;version_id:string;message:string;java_major?:number}>(command, {
        minecraftVersion: selectedVersion,
        loaderVersion: loaderVersion.trim() || "latest"
      });
      setInstalledVersions(old => old.includes(result.version_id) ? old : [...old, result.version_id]);
      setSelectedVersion(result.version_id);
      if (result.java_major) setRequiredJavaMajor(result.java_major);
      setModMessage(result.message + " Profil : " + result.version_id);
    } catch (e) { setModMessage("Échec du loader : " + String(e)); }
    finally { setInstallingMod(false); }
  }
  async function installJava() {
    setInstallingJava(true);
    try {
      const result = await invoke<JavaInfo>("install_java_runtime", { major: requiredJavaMajor });
      setJavaInfo(result);
      setInstallMessage("Java " + requiredJavaMajor + " installé dans Movus.");
    } catch (e) { setInstallMessage("Installation Java impossible : " + String(e)); }
    finally { setInstallingJava(false); }
  }
  async function launchSelectedVersion() {
    if (!activeProfile || !selectedVersion || !installedVersions.includes(selectedVersion)) return;
    setLaunching(true); setLaunchMessage("Démarrage de Minecraft…");
    try {
      const pid = await invoke<number>("launch_minecraft", {
        versionId: selectedVersion,
        username: activeProfile.name,
        accountId: activeProfile.kind === "microsoft" ? activeProfile.id : null,
        memoryGb: prefs.ram,
        offline: activeProfile.kind === "offline"
      });
      setLaunchMessage("Minecraft démarré (PID " + pid + ").");
    } catch (e) { setLaunchMessage("Impossible de lancer Minecraft : " + String(e)); }
    finally { setLaunching(false); }
  }
  async function startMicrosoftLogin() {
    setAuthBusy(true); setAuthMessage("");
    try {
      const data = await invoke<DeviceLogin>("begin_microsoft_login");
      setDeviceLogin(data);
      setAuthMessage("Ouvre le lien Microsoft et saisis le code affiché.");
    } catch (e) { setAuthMessage(String(e)); }
    finally { setAuthBusy(false); }
  }
  async function finishMicrosoftLogin() {
    if (!deviceLogin) return;
    setAuthBusy(true); setAuthMessage("Validation Microsoft en cours…");
    try {
      const account = await invoke<{id:string;name:string}>("complete_microsoft_login", {
        deviceCode: deviceLogin.device_code, interval: deviceLogin.interval, expiresIn: deviceLogin.expires_in
      });
      const profile: Profile = { id: account.id, name: account.name, kind: "microsoft", createdAt: Date.now() };
      setProfiles(old => [...old.filter(p => p.id !== account.id), profile]);
      setActiveId(account.id); setDeviceLogin(null);
      setAuthMessage("Compte Microsoft connecté : " + account.name);
    } catch (e) { setAuthMessage(String(e)); }
    finally { setAuthBusy(false); }
  }

  const activeProfile = useMemo(() => profiles.find(p => p.id === activeId) ?? null, [profiles, activeId]);
  const changePref = <K extends keyof Preferences>(key: K, value: Preferences[K]) => setPrefs(old => ({ ...old, [key]: value }));
  function addOfflineProfile(event: FormEvent) {
    event.preventDefault();
    const name = profileName.trim();
    if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) { setProfileError("Le pseudo doit contenir 3 à 16 caractères : lettres, chiffres ou _."); return; }
    if (profiles.some(p => p.name.toLowerCase() === name.toLowerCase())) { setProfileError("Ce pseudo existe déjà dans tes profils."); return; }
    const profile: Profile = { id: crypto.randomUUID(), name, kind: "offline", createdAt: Date.now() };
    setProfiles(old => [...old, profile]); setActiveId(profile.id); setProfileName(""); setProfileError(""); setShowAccountForm(false);
  }
  function removeProfile(id: string) {
    setProfiles(old => old.filter(p => p.id !== id));
    if (activeId === id) setActiveId(profiles.find(p => p.id !== id)?.id ?? null);
  }

  return <main className={`shell ${prefs.reduceMotion ? "reduce-motion" : ""}`}>
    <div className="world-background" aria-hidden="true">
      {prefs.backgroundEnabled && videoAvailable && <video className="world-video" autoPlay muted loop playsInline onError={() => setVideoAvailable(false)}><source src="/backgrounds/launcher.mp4" type="video/mp4" /></video>}
      <div className="world-overlay" />
      <div className="pixel-stars" />
    </div>
    <aside className={`sidebar ${mobileNav ? "sidebar-open" : ""}`}>
      <div className="brand"><div className="brand-mark">M</div><div><b>MOVUS</b><span>JAVA EDITION</span></div><button className="mobile-close" onClick={() => setMobileNav(false)} aria-label="Fermer le menu"><X size={19}/></button></div>
      <div className="nav-label">MENU</div>
      <nav>{nav.map(item => { const Icon = item.icon; return <button key={item.id} className={`nav-item ${page === item.id ? "active" : ""}`} onClick={() => { setPage(item.id); setMobileNav(false); }}><Icon size={18}/>{item.label}</button>; })}</nav>
      <div className="sidebar-bottom">
        <button className="account-card" onClick={() => { setPage("accounts"); setMobileNav(false); }}>
          <div className="avatar"><UserRound size={18}/></div><div className="account-copy"><b>{activeProfile?.name ?? "Aucun profil"}</b><span>{activeProfile ? (activeProfile.kind === "offline" ? "Profil local hors ligne" : "Compte Microsoft") : "Ajouter un compte"}</span></div><ChevronDown size={15}/>
        </button>
        <div className="version-tag"><ShieldCheck size={14}/> Launcher indépendant · 0.2.0</div>
      </div>
    </aside>
    {mobileNav && <button className="mobile-scrim" aria-label="Fermer le menu" onClick={() => setMobileNav(false)} />}
    <section className="main">
      <header className="topbar"><div className="topbar-left"><button className="mobile-menu" onClick={() => setMobileNav(true)} aria-label="Ouvrir le menu"><Menu size={20}/></button><div className="crumb">MOVUS <span>/</span> {nav.find(n => n.id === page)?.label.toUpperCase()}</div></div><div className="top-status"><i/> {activeProfile ? `PROFIL : ${activeProfile.name.toUpperCase()}` : "AUCUN PROFIL ACTIF"}</div></header>
      {page === "home" && <div className="content">
        <section className="hero"><div className="hero-content"><div className="eyebrow"><span/> MINECRAFT JAVA EDITION</div><h1>Votre monde.<br/><em>Vos règles.</em></h1><p>Un launcher pensé pour retrouver rapidement tes mondes et tes installations.</p><div className="hero-actions"><button className="primary" onClick={() => setPage("installations")}><Download size={17}/> Mes installations</button><button className="secondary" onClick={() => setPage("accounts")}><UserRound size={17}/> Gérer mes comptes</button></div></div><div className="hero-version">MOVUS <span>0.2.0 · PREVIEW</span></div><div className="hero-cube cube-one"/><div className="hero-cube cube-two"/></section>
        <div className="section-heading"><div><div className="eyebrow muted">ESPACE DE JEU</div><h2>Prêt à jouer ?</h2></div><span className="subtle">Ta prochaine session commence ici.</span></div>
        <div className="launch-card"><div className="game-icon"><Gamepad2 size={26}/></div><div className="launch-info"><b>Minecraft: Java Edition</b><span>{activeProfile ? `Profil sélectionné : ${activeProfile.name}` : "Choisis un profil pour commencer"} · Installation, profils et lancement intégrés</span></div><button className="play-button" disabled={!activeProfile || !selectedVersion || !installedVersions.includes(selectedVersion) || launching} onClick={launchSelectedVersion}><Play size={17} fill="currentColor"/> {launching ? "Démarrage…" : "Jouer"}</button></div>
        <div className="notice"><AlertCircle size={17}/><span>{launchMessage || (activeProfile ? "Choisis une version dans Installations, installe-la et lance-la ici." : "Ajoute un profil local ou connecte ton compte Microsoft pour commencer.")}</span></div>
        <div className="feature-grid"><div className="feature"><div className="feature-icon"><Download/></div><b>Téléchargements intelligents</b><p>Téléchargements concurrents, cache et vérification SHA-1 des fichiers Mojang.</p></div><div className="feature"><div className="feature-icon"><HardDrive/></div><b>Installations isolées</b><p>Versions vanilla et profils Fabric, Forge et NeoForge.</p></div><div className="feature"><div className="feature-icon"><ShieldCheck/></div><b>Authentification sûre</b><p>Connexion Microsoft officielle sans collecte de mot de passe.</p></div></div>
      </div>}
      {page === "installations" && <div className="content narrow"><div className="eyebrow muted">GESTION DU JEU</div><h1 className="page-title">Installations</h1><p className="page-lead">Prépare tes environnements Minecraft indépendants.</p><div className="panel"><div className="panel-title"><Blocks size={19}/> Nouvelle installation</div><label htmlFor="mc-version">Version Minecraft</label><select id="mc-version" value={selectedVersion} onChange={e => setSelectedVersion(e.target.value)}>
<option value="">Sélectionner une version…</option>
{versions.filter(v => v.kind === "release").slice(0, 40).map(v => <option key={v.id} value={v.id}>{v.id} · Release</option>)}
{versions.filter(v => v.kind === "snapshot").slice(0, 20).map(v => <option key={v.id} value={v.id}>{v.id} · Snapshot</option>)}
{installedVersions.filter(id => !versions.some(v => v.id === id)).map(id => <option key={id} value={id}>{id} · Installée</option>)}
</select>
<div className="info-row"><Download size={18}/><div><b>{versions.length ? versions.length + " versions Mojang disponibles" : "Chargement du manifeste Mojang…"}</b><span>Catalogue officiel actualisé. <button className="text-button" onClick={refreshVersions} disabled={versionsLoading}>{versionsLoading ? "Actualisation…" : "Actualiser"}</button></span></div></div><div className="info-row"><ShieldCheck size={18}/><div><b>Fichiers officiels uniquement</b><span>Les bibliothèques et assets seront récupérés depuis les manifestes Mojang.</span></div></div><button className="primary full" disabled={!selectedVersion || !versions.some(v => v.id === selectedVersion) || installing} onClick={installSelectedVersion}><Download size={17}/> {installing ? "Installation en cours…" : "Installer " + (selectedVersion || "Minecraft")}</button>
<button className="secondary full" disabled={!selectedVersion || installing || !versions.some(v => v.id === selectedVersion)} onClick={repairSelectedVersion}>Vérifier / réparer cette version</button>
{installMessage && <div className="notice"><AlertCircle size={17}/><span>{installMessage}</span></div>}
</div><div className="panel">
<div className="panel-title"><Blocks size={19}/> Mod loaders</div>
<label htmlFor="loader-kind">Loader</label>
<select id="loader-kind" value={loaderKind} onChange={e => setLoaderKind(e.target.value)}>
<option value="fabric">Fabric</option><option value="forge">Forge</option><option value="neoforge">NeoForge</option>
</select>
<label htmlFor="loader-version" style={{marginTop:16}}>Version du loader</label>
<input id="loader-version" value={loaderVersion} onChange={e => setLoaderVersion(e.target.value)} placeholder="latest pour Fabric, version exacte pour Forge/NeoForge"/>
<p className="hint">Installe d'abord la version Minecraft sélectionnée. Fabric utilise le profil officiel Fabric Meta. Forge et NeoForge lancent leurs installateurs officiels.</p>
<button className="primary full" disabled={!selectedVersion || !versions.some(v => v.id === selectedVersion) || installingMod} onClick={installLoader}><Download size={16}/>{installingMod ? "Installation du loader…" : "Installer " + loaderKind}</button>
{modMessage && <div className="notice"><AlertCircle size={17}/><span>{modMessage}</span></div>}
</div><div className="panel secondary-panel"><b>Java détecté</b><div className="info-row"><Monitor size={18}/><div><b>{javaInfo ? "Java " + (javaInfo.major ?? "?") + " détecté" : "Java non détecté"}</b><span>{javaInfo?.executable ?? "Aucun runtime Java Movus installé."}</span></div></div><button className="secondary full" onClick={installJava} disabled={installingJava}><Download size={16}/>{installingJava ? "Téléchargement de Java…" : "Installer Java " + requiredJavaMajor + " (Temurin)"}</button><b>Fonctionnalités restantes</b><div className="check-list"><span><CheckCircle2/> Profils Release et Snapshot</span><span><CheckCircle2/> Fabric, Forge, NeoForge et Quilt</span><span><CheckCircle2/> Réparation et vérification des fichiers</span><span><CheckCircle2/> Journaux et rapports de crash</span></div></div></div>}
      {page === "accounts" && <div className="content narrow"><div className="eyebrow muted">IDENTITÉ DU JOUEUR</div><h1 className="page-title">Comptes & profils</h1><p className="page-lead">Gère ton compte Microsoft officiel ou crée un profil local hors ligne.</p>
        <div className="account-choice"><div className="choice-icon official"><ShieldCheck/></div><div className="choice-copy"><b>Compte officiel Microsoft</b><span>Microsoft → Xbox Live → XSTS → Minecraft Services.</span><small>Configure MOVUS_MICROSOFT_CLIENT_ID dans Windows pour activer la connexion.</small></div><button className="primary" onClick={startMicrosoftLogin} disabled={authBusy}><LogIn size={16}/> {authBusy ? "Connexion…" : "Connecter"}</button></div>
        {deviceLogin && <div className="panel profile-form"><b>Autoriser Movus avec Microsoft</b><p className="hint">Ouvre le portail Microsoft, puis saisis ce code. Ne le partage avec personne.</p><a className="auth-link" href={deviceLogin.verification_uri} target="_blank" rel="noreferrer">{deviceLogin.verification_uri}</a><div className="device-code">{deviceLogin.user_code}</div><button className="primary full" disabled={authBusy} onClick={finishMicrosoftLogin}>J'ai autorisé Movus</button></div>}
        {authMessage && <div className="notice"><AlertCircle size={17}/><span>{authMessage}</span></div>}
        <div className="account-choice"><div className="choice-icon local"><UserRound/></div><div className="choice-copy"><b>Profil local hors ligne</b><span>Un pseudo local pour les sessions hors ligne autorisées.</span><small>Pas d'accès aux serveurs exigeant une authentification officielle, ni aux services de compte/skins Microsoft.</small></div><button className="primary" onClick={() => setShowAccountForm(v => !v)}><UserPlus size={16}/> Ajouter</button></div>
        {showAccountForm && <form className="panel profile-form" onSubmit={addOfflineProfile}><label htmlFor="profile-name">Pseudo du profil</label><input id="profile-name" autoFocus maxLength={16} value={profileName} onChange={e => setProfileName(e.target.value)} placeholder="Exemple : Noxo_123"/>{profileError && <p className="form-error">{profileError}</p>}<div className="form-actions"><button type="button" className="secondary" onClick={() => {setShowAccountForm(false);setProfileError("");}}>Annuler</button><button type="submit" className="primary">Créer le profil</button></div></form>}
        <div className="section-heading compact-heading"><div><div className="eyebrow muted">MES PROFILS</div><h2>{profiles.length} profil{profiles.length > 1 ? "s" : ""}</h2></div></div>
        {profiles.length === 0 ? <div className="empty-state"><UserRound size={27}/><b>Aucun profil pour le moment</b><span>Crée un profil local ou connecte ton compte Microsoft quand l'authentification sera disponible.</span></div> : <div className="profile-list">{profiles.map(profile => <div className={`profile-row ${activeId === profile.id ? "selected" : ""}`} key={profile.id}><div className="avatar"><UserRound size={18}/></div><div className="profile-meta"><b>{profile.name}</b><span>{profile.kind === "offline" ? "Profil local · hors ligne" : "Compte Microsoft"}</span></div>{activeId === profile.id ? <span className="active-pill">Actif</span> : <button className="secondary small-button" onClick={() => setActiveId(profile.id)}>Sélectionner</button>}<button className="icon-button danger" aria-label={`Supprimer ${profile.name}`} onClick={() => removeProfile(profile.id)}><Trash2 size={16}/></button></div>)}</div>}
      </div>}
      {page === "settings" && <div className="content narrow"><div className="eyebrow muted">PERSONNALISATION</div><h1 className="page-title">Paramètres</h1><p className="page-lead">Configure l'apparence et les ressources de Movus.</p>
        <div className="panel"><div className="panel-title"><Monitor size={19}/> Performances</div><label htmlFor="ram">Mémoire vive allouée</label><div className="ram-value">{prefs.ram} <span>Go</span></div><input id="ram" type="range" min="2" max="16" step="1" value={prefs.ram} onChange={e => changePref("ram", Number(e.target.value))}/><div className="range-labels"><span>2 Go</span><span>16 Go</span></div><p className="hint">Préférence enregistrée localement et appliquée au prochain lancement de Minecraft.</p></div>
        <div className="panel settings-panel"><div className="panel-title"><Film size={19}/> Arrière-plan animé</div><div className="setting-row"><div><b>Activer le fond animé</b><span>Lit le fichier launcher.mp4 s'il est présent.</span></div><input type="checkbox" checked={prefs.backgroundEnabled} onChange={e => changePref("backgroundEnabled", e.target.checked)}/></div><div className="background-slot"><FolderOpen size={20}/><div><b>Emplacement du fond</b><code>apps/desktop/public/backgrounds/launcher.mp4</code><span>Ajoute ton fichier MP4 dans ce dossier GitHub. Le launcher le chargera automatiquement.</span></div></div><div className="setting-row"><div><b>Réduire les animations</b><span>Respecte les préférences de mouvement réduit.</span></div><input type="checkbox" checked={prefs.reduceMotion} onChange={e => changePref("reduceMotion", e.target.checked)}/></div></div>
      </div>}
    </section>
  </main>;
}
