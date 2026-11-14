const one = <template>
  I am a template
</template>

class Thing extends Component {
  @tracked foo = 'bar';

  <template>
    <template id="nested">here</template>
    <template />
    <template>
      <template>wow</template>
    </template>

    normal content

    <b>an open b tag</b>
  </template>
}

<template>
  does this work?

  <template>
    {{!-- <template>commented out</template> --}}
    {{!-- </template> --}}
  </template>
</template>
