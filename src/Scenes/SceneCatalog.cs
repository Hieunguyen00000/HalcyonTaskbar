namespace AudioTaskbar;

/// <summary>
/// Taskbar scene ids. <see cref="Diorama"/> is the living regional weather scene (default).
/// The cinematic ids are original procedural, audio-reactive panoramas.
/// </summary>
internal static class SceneCatalog
{
    public const string Diorama = "diorama";

    public static readonly string[] CinematicIds =
    {
        "leaf-twilight",
        "pirate-horizon",
        "martial-aura",
        "wisteria-breath",
        "beyond-walls",
        "spice-dunes",
        "cosmic-portal",
        "neon-metropolis",
        "mana-sky",
        "grimoire-storm",
        "heroic-dawn",
        "blood-moon-alley",
        "floating-castle",
        "shadow-monarch",
        "ink-sword-qi"
    };

    public static readonly string[] AllIds = new[] { Diorama }.Concat(CinematicIds).ToArray();

    public static bool IsCinematic(string? id) => CinematicIds.Contains(Normalize(id), StringComparer.Ordinal);

    public static bool WantsAudio(AppConfig cfg) => IsCinematic(cfg.SceneMode);

    public static string Normalize(string? id)
    {
        var s = (id ?? "").Trim().ToLowerInvariant().Replace('_', '-');
        return s switch
        {
            "" or "diorama" or "scene" or "weather" or "default" or "living" => Diorama,
            "leaf-twilight" or "ninja-twilight" or "sakura-twilight" => "leaf-twilight",
            "pirate-horizon" or "grand-horizon" or "ocean-horizon" => "pirate-horizon",
            "martial-aura" or "martial-sky" or "aura-sky" => "martial-aura",
            "wisteria-breath" or "wisteria" or "flowing-breath" => "wisteria-breath",
            "beyond-walls" or "walls" or "wall-dusk" => "beyond-walls",
            "spice-dunes" or "dunes" or "desert-dunes" => "spice-dunes",
            "cosmic-portal" or "portal" or "nebula-portal" => "cosmic-portal",
            "neon-metropolis" or "neon-city" or "laser-night" => "neon-metropolis",
            "mana-sky" or "turning-point" or "fantasy-plains" => "mana-sky",
            "grimoire-storm" or "grimoire" or "anti-magic" => "grimoire-storm",
            "heroic-dawn" or "hero-dawn" or "plus-dawn" => "heroic-dawn",
            "blood-moon-alley" or "blood-moon" or "neon-alley" => "blood-moon-alley",
            "floating-castle" or "sky-castle" or "cloud-castle" => "floating-castle",
            "shadow-monarch" or "shadow-sovereign" or "abyss-mist" => "shadow-monarch",
            "ink-sword-qi" or "ink-wash" or "sword-qi" => "ink-sword-qi",
            _ => AllIds.Contains(s, StringComparer.Ordinal) ? s : Diorama
        };
    }

    public static IReadOnlyList<(string Id, string Label)> PickList()
        => AllIds.Select(id => (id, S.Scene(id))).ToArray();

    public static CinematicScene Create(string id) => Normalize(id) switch
    {
        "leaf-twilight" => new LeafTwilightScene(),
        "pirate-horizon" => new PirateHorizonScene(),
        "martial-aura" => new MartialAuraScene(),
        "wisteria-breath" => new WisteriaBreathScene(),
        "beyond-walls" => new BeyondWallsScene(),
        "spice-dunes" => new SpiceDunesScene(),
        "cosmic-portal" => new CosmicPortalScene(),
        "neon-metropolis" => new NeonMetropolisScene(),
        "mana-sky" => new ManaSkyScene(),
        "grimoire-storm" => new GrimoireStormScene(),
        "heroic-dawn" => new HeroicDawnScene(),
        "blood-moon-alley" => new BloodMoonAlleyScene(),
        "floating-castle" => new FloatingCastleScene(),
        "shadow-monarch" => new ShadowMonarchScene(),
        "ink-sword-qi" => new InkSwordQiScene(),
        _ => new LeafTwilightScene()
    };
}
