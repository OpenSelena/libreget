-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# JNA & UniFFI bindings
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
-keep class uniffi.libreget_mobile.** { *; }
-keepclassmembers class uniffi.libreget_mobile.** { *; }
-keep interface uniffi.libreget_mobile.** { *; }

# JNI TLS verifier & native engine entry points
-keep class com.openselena.libreget.core.LibreGetTls { *; }
-keep class org.rustls.** { *; }
-dontwarn org.rustls.**
-keep class com.openselena.libreget.engine.LibreGetEngine { *; }
-keep class com.openselena.libreget.app.LibreGetApplication { *; }
-keep class com.openselena.libreget.app.MainActivity { *; }
-keep class com.openselena.libreget.app.core.DownloadService { *; }
