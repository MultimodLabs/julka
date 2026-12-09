<script lang="ts">
  import { Streamdown, type StreamdownProps } from 'streamdown-svelte';
  import githubDarkDefault from '@shikijs/themes/github-dark-default';
  import { cn } from '#lib/utils.js';

  let { content, class: className, ...restProps }: StreamdownProps = $props();
</script>

<div class={cn('w-full [&>*:first-child]:mt-0 [&>*:last-child]:mb-0', className)}>
  <Streamdown
    {content}
    baseTheme="shadcn"
    shikiTheme="github-dark-default"
    shikiThemes={{ 'github-dark-default': githubDarkDefault }}
    {...restProps}
  />
</div>
