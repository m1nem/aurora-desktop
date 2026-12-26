// AURORA_PATCH: settings store v4 - plugins, custom themes and player palette
import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import { DEFAULT_DISCORD_APP_ID, type DiscordAppIdMode } from '@/lib/discordConfig';
import {
  DEFAULT_PLUGIN_PREFERENCES,
  normalizePluginPreferences,
  type PluginId,
  type PluginPreferences,
} from '@/lib/plugins';
import {
  DEFAULT_PLAYER_CUSTOMIZATION,
  customizationForTheme,
  normalizeCustomization,
  normalizeTheme,
  normalizeUiMode,
  DEFAULT_UI_MODE,
  type PlayerCustomization,
  type UiMode,
  type ThemeId,
} from '@/lib/themes';
import {
  DEFAULT_USER_PREFERENCES,
  normalizeCommunityPluginStates,
  sanitizeCustomCss,
} from '@/lib/preferences';
import type { UserPreferences } from '@/types';
import {
  EQUALIZER_PRESETS,
  FLAT_EQUALIZER_GAINS,
  inferEqualizerPreset,
  isEqualizerPresetId,
  normalizeEqualizerGains,
  type EqualizerPresetId,
} from '@/lib/equalizer';
import type { TitleBarMode } from '@/lib/windowDecorations';
import {
  completeOnboardingState,
  onboardingStateFromPersistence,
} from '@/lib/onboardingState';
import { lyricsDisplayModeFromPersistence } from '@/lib/lyricsDisplayPreference';
import { APP_VERSION, PREVIOUS_APP_VERSION } from '@/lib/appInfo';

export { DEFAULT_DISCORD_APP_ID };
export type Theme = ThemeId;

interface SettingsState {
  discordEnabled: boolean;
  discordMode: DiscordAppIdMode;
  discordCustomAppId: string;
  /** Effective ID used by the player/Discord IPC. */
  discordAppId: string;
  theme: ThemeId;
  plugins: PluginPreferences;
  communityPlugins: Record<string, boolean>;
  customCss: string;
  playerCustomization: PlayerCustomization;
  uiMode: UiMode;
  glassEffects: boolean;
  /**
   * User whose profile preferences are currently hydrated into this store.
   * Community plugins must not execute from stale localStorage flags before
   * the signed-in user's profile has replaced them.
   */
  profileHydratedUserId: string | null;
  audioOutputDeviceId: string | null;
  audioOutputDeviceName: string | null;
  equalizerEnabled: boolean;
  equalizerGains: number[];
  equalizerPreset: EqualizerPresetId;
  volumeNormalizationEnabled: boolean;
  visualizationEnabled: boolean;
  titleBarMode: TitleBarMode;
  lyricsDisplayMode: 'original' | 'romanized';
  onboardingCompleted: boolean;
  onboardingOpen: boolean;
  /** Last app version whose changelog the user has seen. */
  lastSeenVersion: string | null;

  setDiscordEnabled: (v: boolean) => void;
  setDiscordMode: (mode: DiscordAppIdMode) => void;
  setDiscordCustomAppId: (v: string) => void;
  setTheme: (t: ThemeId) => void;
  setPlugin: (id: PluginId, enabled: boolean) => void;
  setCommunityPlugin: (id: string, enabled: boolean) => void;
  removeCommunityPlugin: (id: string) => void;
  setCustomCss: (css: string) => void;
  setPlayerCustomization: (patch: Partial<PlayerCustomization>) => void;
  setUiMode: (mode: UiMode) => void;
  setGlassEffects: (enabled: boolean) => void;
  setAudioOutputDevice: (deviceId: string | null, deviceName?: string | null) => void;
  setEqualizerEnabled: (enabled: boolean) => void;
  setEqualizerGain: (band: number, gainDb: number) => void;
  setEqualizerPreset: (preset: Exclude<EqualizerPresetId, 'custom'>) => void;
  resetEqualizer: () => void;
  setVolumeNormalizationEnabled: (enabled: boolean) => void;
  setVisualizationEnabled: (enabled: boolean) => void;
  setTitleBarMode: (mode: TitleBarMode) => void;
  setLyricsDisplayMode: (mode: 'original' | 'romanized') => void;
  setOnboardingOpen: (open: boolean) => void;
  completeOnboarding: () => void;
  setLastSeenVersion: (version: string) => void;
  hydrateFromProfile: (
    preferences?: UserPreferences | null,
    userId?: string | null
  ) => void;
  reset: () => void;
}

const initialPreferences = {
  theme: DEFAULT_USER_PREFERENCES.theme,
  plugins: { ...DEFAULT_USER_PREFERENCES.plugins },
  communityPlugins: { ...DEFAULT_USER_PREFERENCES.communityPlugins },
  customCss: DEFAULT_USER_PREFERENCES.customCss,
  playerCustomization: { ...DEFAULT_USER_PREFERENCES.playerCustomization },
  uiMode: DEFAULT_USER_PREFERENCES.uiMode ?? DEFAULT_UI_MODE,
  glassEffects: true,
};

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      discordEnabled: true,
      discordMode: 'default',
      discordCustomAppId: DEFAULT_DISCORD_APP_ID,
      discordAppId: DEFAULT_DISCORD_APP_ID,
      ...initialPreferences,
      uiMode: DEFAULT_UI_MODE,
      glassEffects: true,
      profileHydratedUserId: null,
      audioOutputDeviceId: null,
      audioOutputDeviceName: null,
      equalizerEnabled: false,
      equalizerGains: [...FLAT_EQUALIZER_GAINS],
      equalizerPreset: 'flat',
      volumeNormalizationEnabled: false,
      visualizationEnabled: true,
      titleBarMode: 'custom',
      lyricsDisplayMode: 'original',
      onboardingCompleted: false,
      onboardingOpen: true,
      lastSeenVersion: null,

      setDiscordEnabled: (v) => set({ discordEnabled: v }),
      setDiscordMode: (mode) =>
        set((state) => ({
          discordMode: mode,
          discordAppId:
            mode === 'default'
              ? DEFAULT_DISCORD_APP_ID
              : state.discordCustomAppId.trim() || DEFAULT_DISCORD_APP_ID,
        })),
      setDiscordCustomAppId: (value) => {
        const next = value.trim();
        set((state) => ({
          discordCustomAppId: next,
          discordAppId:
            state.discordMode === 'custom'
              ? next || DEFAULT_DISCORD_APP_ID
              : state.discordAppId,
        }));
      },
      setTheme: (theme) =>
        set((state) => {
          const nextTheme = normalizeTheme(theme);
          return {
            theme: nextTheme,
            playerCustomization: {
              ...customizationForTheme(nextTheme),
              fontSize: state.playerCustomization.fontSize,
            },
          };
        }),
      setPlugin: (id, enabled) =>
        set((state) => ({
          plugins: {
            ...state.plugins,
            [id]: enabled,
          },
          ...(id === 'equalizer' ? { equalizerEnabled: enabled } : {}),
        })),
      setCommunityPlugin: (id, enabled) =>
        set((state) => ({
          communityPlugins: normalizeCommunityPluginStates({
            ...state.communityPlugins,
            [id]: enabled,
          }),
        })),
      removeCommunityPlugin: (id) =>
        set((state) => {
          const communityPlugins = { ...state.communityPlugins };
          delete communityPlugins[id];
          return { communityPlugins };
        }),
      setCustomCss: (css) => set({ customCss: sanitizeCustomCss(css) }),
      setAudioOutputDevice: (deviceId, deviceName = null) =>
        set({
          audioOutputDeviceId: deviceId,
          audioOutputDeviceName: deviceName,
        }),
      setEqualizerEnabled: (enabled) =>
        set((state) => ({
          equalizerEnabled: enabled,
          plugins: { ...state.plugins, equalizer: enabled },
        })),
      setEqualizerGain: (band, gainDb) =>
        set((state) => {
          if (!Number.isInteger(band) || band < 0 || band >= state.equalizerGains.length) {
            return state;
          }
          const equalizerGains = [...state.equalizerGains];
          equalizerGains[band] = gainDb;
          return {
            equalizerGains: normalizeEqualizerGains(equalizerGains),
            equalizerPreset: 'custom',
          };
        }),
      setEqualizerPreset: (preset) => {
        const selected = EQUALIZER_PRESETS.find((item) => item.id === preset);
        if (!selected) return;
        set((state) => ({
          equalizerEnabled: true,
          equalizerGains: [...selected.gains],
          equalizerPreset: selected.id,
          plugins: { ...state.plugins, equalizer: true },
        }));
      },
      resetEqualizer: () =>
        set({
          equalizerGains: [...FLAT_EQUALIZER_GAINS],
          equalizerPreset: 'flat',
        }),
      setVolumeNormalizationEnabled: (enabled) =>
        set({ volumeNormalizationEnabled: enabled }),
      setVisualizationEnabled: (enabled) =>
        set({ visualizationEnabled: enabled }),
      setTitleBarMode: (mode) => set({ titleBarMode: mode }),
      setLyricsDisplayMode: (mode) => set({ lyricsDisplayMode: mode }),
      setOnboardingOpen: (open) => set({ onboardingOpen: open }),
      completeOnboarding: () => set(completeOnboardingState()),
      setLastSeenVersion: (version) => set({ lastSeenVersion: version }),
      setPlayerCustomization: (patch) =>
        set((state) => ({
          playerCustomization: normalizeCustomization(
            { ...state.playerCustomization, ...patch },
            state.playerCustomization
          ),
        })),
      setUiMode: (mode) => set({ uiMode: normalizeUiMode(mode) }),
      setGlassEffects: (enabled) => set({ glassEffects: enabled }),
      hydrateFromProfile: (preferences, userId) => {
        if (!preferences) return;
        const plugins = normalizePluginPreferences(preferences.plugins);
        set({
          theme: normalizeTheme(preferences.theme),
          plugins,
          equalizerEnabled: plugins.equalizer,
          communityPlugins: normalizeCommunityPluginStates(
            preferences.communityPlugins
          ),
          customCss: sanitizeCustomCss(preferences.customCss),
          playerCustomization: normalizeCustomization(
            preferences.playerCustomization,
            customizationForTheme(normalizeTheme(preferences.theme))
          ),
          ...(preferences.uiMode !== undefined
            ? { uiMode: normalizeUiMode(preferences.uiMode) }
            : {}),
          ...(preferences.glassEffects !== undefined
            ? { glassEffects: preferences.glassEffects !== false }
            : {}),
          profileHydratedUserId: userId ?? null,
        });
      },
      reset: () =>
        set({
          discordEnabled: true,
          discordMode: 'default',
          discordCustomAppId: DEFAULT_DISCORD_APP_ID,
          discordAppId: DEFAULT_DISCORD_APP_ID,
          theme: initialPreferences.theme,
          plugins: { ...initialPreferences.plugins },
          communityPlugins: { ...initialPreferences.communityPlugins },
          customCss: initialPreferences.customCss,
          playerCustomization: { ...initialPreferences.playerCustomization },
          uiMode: DEFAULT_UI_MODE,
          glassEffects: true,
          audioOutputDeviceId: null,
          audioOutputDeviceName: null,
          equalizerEnabled: false,
          equalizerGains: [...FLAT_EQUALIZER_GAINS],
          equalizerPreset: 'flat',
          volumeNormalizationEnabled: false,
          visualizationEnabled: true,
          titleBarMode: 'custom',
          lyricsDisplayMode: 'original',
          lastSeenVersion: APP_VERSION,
        }),
    }),
    {
      name: 'aurora-settings',
      partialize: ({ onboardingOpen: _onboardingOpen, ...persistedState }) =>
        persistedState,
      merge: (persistedState, currentState) => {
        const persisted = (persistedState ?? {}) as Partial<SettingsState>;
        const theme = normalizeTheme(persisted.theme);
        const legacyCustom =
          persisted.discordAppId &&
          persisted.discordAppId !== DEFAULT_DISCORD_APP_ID
            ? persisted.discordAppId
            : DEFAULT_DISCORD_APP_ID;
        const discordMode: DiscordAppIdMode =
          persisted.discordMode === 'custom' ||
          (!persisted.discordMode && legacyCustom !== DEFAULT_DISCORD_APP_ID)
            ? 'custom'
            : 'default';
        const discordCustomAppId = (
          persisted.discordCustomAppId ?? legacyCustom
        ).trim() || DEFAULT_DISCORD_APP_ID;
        const plugins = normalizePluginPreferences(
          persisted.plugins,
          DEFAULT_PLUGIN_PREFERENCES
        );
        const equalizerEnabled =
          persisted.equalizerEnabled ?? plugins.equalizer;
        plugins.equalizer = equalizerEnabled;
        return {
          ...currentState,
          ...persisted,
          // Never trust a persisted hydration marker across page loads.
          profileHydratedUserId: null,
          discordEnabled: persisted.discordEnabled ?? true,
          audioOutputDeviceId: persisted.audioOutputDeviceId ?? null,
          audioOutputDeviceName: persisted.audioOutputDeviceName ?? null,
          equalizerEnabled,
          equalizerGains: normalizeEqualizerGains(persisted.equalizerGains),
          equalizerPreset: (() => {
            const gains = normalizeEqualizerGains(persisted.equalizerGains);
            const preset = isEqualizerPresetId(persisted.equalizerPreset)
              ? persisted.equalizerPreset
              : inferEqualizerPreset(gains);
            return preset !== 'custom' && inferEqualizerPreset(gains) !== preset
              ? 'custom'
              : preset;
          })(),
          volumeNormalizationEnabled:
            persisted.volumeNormalizationEnabled === true,
          visualizationEnabled: persisted.visualizationEnabled !== false,
          titleBarMode: persisted.titleBarMode === 'native' ? 'native' : 'custom',
          lyricsDisplayMode: lyricsDisplayModeFromPersistence(
            persisted.lyricsDisplayMode
          ),
          ...onboardingStateFromPersistence(persisted.onboardingCompleted),
          lastSeenVersion:
            typeof persisted.lastSeenVersion === 'string' &&
            persisted.lastSeenVersion.trim()
              ? persisted.lastSeenVersion.trim()
              : persisted.onboardingCompleted === true
                ? PREVIOUS_APP_VERSION
                : APP_VERSION,
          discordMode,
          discordCustomAppId,
          discordAppId:
            discordMode === 'custom'
              ? discordCustomAppId
              : DEFAULT_DISCORD_APP_ID,
          theme,
          plugins,
          communityPlugins: normalizeCommunityPluginStates(
            persisted.communityPlugins
          ),
          customCss: sanitizeCustomCss(persisted.customCss),
          playerCustomization: normalizeCustomization(
            persisted.playerCustomization,
            customizationForTheme(theme)
          ),
          uiMode: normalizeUiMode(persisted.uiMode),
          glassEffects: persisted.glassEffects !== false,
        };
      },
    }
  )
);

/** Snapshot consumed by profile-sync and the preferences API. */
export function settingsPreferencesSnapshot(
  state: Pick<
    SettingsState,
    | 'theme'
    | 'uiMode'
    | 'glassEffects'
    | 'plugins'
    | 'communityPlugins'
    | 'customCss'
    | 'playerCustomization'
  >
): UserPreferences {
  return {
    theme: normalizeTheme(state.theme),
    uiMode: normalizeUiMode(state.uiMode),
    glassEffects: state.glassEffects !== false,
    plugins: normalizePluginPreferences(state.plugins),
    communityPlugins: normalizeCommunityPluginStates(state.communityPlugins),
    customCss: sanitizeCustomCss(state.customCss),
    playerCustomization: {
      ...DEFAULT_PLAYER_CUSTOMIZATION,
      ...state.playerCustomization,
    },
  };
}
