// SPDX-License-Identifier: AGPL-3.0-or-later
// A BepInEx mod for Hollow Knight: Silksong that writes the area you are in to the file
// SILKSONG_AREA_FILE names, by the game's own name for it, such as GREYMOOR, or NONE in the main
// menu. It changes nothing in the game.
using System;
using System.IO;
using BepInEx;
using UnityEngine;
using UnityEngine.SceneManagement;

[BepInPlugin("zululima.silksong-area-file", "Area file", "1.0.0")]
public class AreaFile : BaseUnityPlugin
{
    string file, last;
    float next;

    void Awake()
    {
        file = Environment.GetEnvironmentVariable("SILKSONG_AREA_FILE");
        enabled = !string.IsNullOrEmpty(file);
    }

    void Update()
    {
        if (Time.unscaledTime < next) return;
        next = Time.unscaledTime + 0.5f;
        try
        {
            var area = Area();
            if (area == null || area == last) return;
            File.WriteAllText(file, area + "\n");
            last = area;
        }
        catch (Exception e)
        {
            // An update of the game can rename what this reads.
            Logger.LogError(e);
            enabled = false;
        }
    }

    // Null while a scene loads. Read from the scene itself: GameManager's own GetCurrentMapZone
    // stores what it finds, and the game would then go on with an answer from between two scenes.
    static string Area()
    {
        if (SceneManager.GetActiveScene().name == "Menu_Title") return "NONE";
        var game = GameManager.UnsafeInstance;
        if (game == null || game.sm == null) return null;
        return game.sm.mapZone.ToString();
    }
}
