# UniFFI: binding Kotlin memanggil simbol JNA secara reflektif; nama kelas dan
# method tidak boleh diobfuskasi.
-keep class app.kaset.mobile.kasetcore.** { *; }
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.Structure { *; }
-keepclassmembers class * extends com.sun.jna.PointerType { *; }
-keepclassmembers class * implements com.sun.jna.Library { *; }

# Media3/ExoPlayer memakai reflection untuk memilih renderer & decoder.
-keep class androidx.media3.** { *; }
-dontwarn androidx.media3.**

-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**
