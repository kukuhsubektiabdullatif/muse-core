; MuseRoom 1.2.0: bersihkan shortcut aplikasi lama supaya desktop dan
; Start Menu hanya menampilkan MuseRoom (ikon logo pintu).
; Data pengguna lama tidak disentuh di sini; aplikasi menyalinnya sendiri
; ke folder data baru pada jalan pertama.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\musecore.lnk"
  Delete "$DESKTOP\Musecore.lnk"
  Delete "$DESKTOP\musecore.exe - Shortcut.lnk"
  Delete "$DESKTOP\Musecore.exe - Shortcut.lnk"
  Delete "$SMPROGRAMS\musecore.lnk"
  Delete "$SMPROGRAMS\Musecore.lnk"
  Delete "$SMPROGRAMS\musecore\musecore.lnk"
  Delete "$SMPROGRAMS\Musecore\Musecore.lnk"
  RMDir "$SMPROGRAMS\musecore"
  RMDir "$SMPROGRAMS\Musecore"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\musecore.lnk"
  Delete "$DESKTOP\Musecore.lnk"
  Delete "$SMPROGRAMS\musecore.lnk"
  Delete "$SMPROGRAMS\Musecore.lnk"
!macroend
