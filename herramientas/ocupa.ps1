# Antes de instalar o de sacar ventanas de prueba: ¿hay un juego o algo a pantalla completa?
Add-Type 'using System;using System.Runtime.InteropServices;public class Estado{[DllImport("shell32.dll")]public static extern int SHQueryUserNotificationState(out int s);}'
$s = 0; [void][Estado]::SHQueryUserNotificationState([ref]$s)
"$s · $(switch ($s) { 2 { 'algo a pantalla completa' } 3 { 'un juego' } 4 { 'una presentación' } 5 { 'libre' } default { 'no molestar' } })"
