# UniFFI: binding Kotlin memanggil simbol JNA secara reflektif; nama kelas dan
# method tidak boleh diobfuskasi.
-keep class app.kaset.mobile.kasetcore.** { *; }
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.Structure { *; }
-keepclassmembers class * extends com.sun.jna.PointerType { *; }
-keepclassmembers class * implements com.sun.jna.Library { *; }

# Media3/ExoPlayer memakai reflection untuk memilih renderer & decoder, dan
# service diinstansiasi lewat nama kelas di manifest.
-keep class androidx.media3.** { *; }
-keep class * extends androidx.media3.session.MediaSessionService { *; }
-dontwarn androidx.media3.**

# Service & model state milik aplikasi dipanggil lintas komponen.
-keep class app.kaset.mobile.audio.** { *; }

# Coil memuat class decoder secara reflektif.
-keep class coil.** { *; }
-dontwarn coil.**

-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**
