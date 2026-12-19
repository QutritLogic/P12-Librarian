<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>P12 Librarian</title>
  <desc>Four piano keys with three black keys between them in a dark frame, and a bookmark ribbon in red hanging over the middle black key, each piece with a hard shadow.</desc>
  <g transform="translate(256 256) scale(1.2) translate(-256 -256)">
    <!-- The frame; one hard shadow, as the terminals. -->
    <rect x="84" y="84" width="344" height="344" rx="26" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <rect x="84" y="84" width="344" height="344" rx="26" fill="{{ icon_body }}" stroke="{{ icon_edge }}" stroke-width="3"/>
    <!-- The white keys. -->
    <g fill="{{ icon_shadow }}" transform="translate(0 8)">
      <rect x="124" y="150" width="60" height="232" rx="10"/>
      <rect x="192" y="150" width="60" height="232" rx="10"/>
      <rect x="260" y="150" width="60" height="232" rx="10"/>
      <rect x="328" y="150" width="60" height="232" rx="10"/>
    </g>
    <g fill="{{ icon_paper }}">
      <rect x="124" y="150" width="60" height="232" rx="10"/>
      <rect x="192" y="150" width="60" height="232" rx="10"/>
      <rect x="260" y="150" width="60" height="232" rx="10"/>
      <rect x="328" y="150" width="60" height="232" rx="10"/>
    </g>
    <!-- The black keys, over the gaps. -->
    <g fill="{{ icon_contrast }}" stroke="{{ icon_edge }}" stroke-width="3">
      <rect x="170" y="140" width="36" height="140" rx="8"/>
      <rect x="306" y="140" width="36" height="140" rx="8"/>
    </g>
    <!-- The bookmark over the middle black key; its hard shadow first. -->
    <path d="M232 112H280V322L256 302L232 322Z" fill="{{ icon_shadow }}" stroke="{{ icon_shadow }}" stroke-width="6" stroke-linejoin="round" transform="translate(0 8)"/>
    <path d="M232 112H280V322L256 302L232 322Z" fill="{{ icon_red }}" stroke="{{ icon_red }}" stroke-width="6" stroke-linejoin="round"/>
  </g>
</svg>
