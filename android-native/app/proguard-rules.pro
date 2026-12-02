-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# UniFFI & JNA bindings
-keep class com.sun.jna.** { *; }
-dontwarn com.sun.jna.**
-dontwarn java.awt.**
-keepclasseswithmembernames class * {
    native <methods>;
}
-keep class * implements com.sun.jna.Library { *; }
-keep class * implements com.sun.jna.Structure { *; }
-keep class * implements com.sun.jna.Callback { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    public <fields>;
    <init>(...);
}
-keep class com.openselena.libreget.ffi.** { *; }
-keepclassmembers class com.openselena.libreget.ffi.** { *; }
-keep interface com.openselena.libreget.ffi.** { *; }

# Keep Android runtime bridges referenced by manifests and workers
-keep class com.openselena.libreget.androidbridge.** { *; }
-keep class com.yausername.** { *; }
-keep class io.github.junkfood02.** { *; }
-keep class org.apache.commons.compress.** { *; }
-keep class org.tukaani.xz.** { *; }
-dontwarn org.apache.commons.compress.**
-dontwarn org.tukaani.xz.**

# AGP 9 R8 full mode strips reflective zero-arg Room constructors unless explicitly kept.
-keep class * extends androidx.room.RoomDatabase {
    <init>();
}
-keep class androidx.work.impl.WorkDatabase_Impl {
    <init>();
}
